"""Tests for the cache key, the publish step and the build environment of ui_demo_bin.py (no cargo is called)."""

import subprocess
import tempfile
import unittest
from pathlib import Path

import ui_demo_bin

FLAGS = "net-hyper ui-from-disk"


def _repo(tmp: Path) -> Path:
    files = {
        "core/members/wordlist/eff_large_wordlist.txt": "abacus\n",
        "core/lib.rs": "fn a() {}\n",
        "core/web_gui/ui/index.html": "<p>one</p>",
        "core/web_gui/e2e/spec.ts": "one",
        "core/NOTES.md": "one",
        "Makefile": "all:\n",
    }
    for name, text in files.items():
        path = tmp / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    subprocess.run(["git", "init", "-q"], cwd=tmp, check=True)
    return tmp


class UiDemoKey(unittest.TestCase):
    def setUp(self):
        self._dir = tempfile.TemporaryDirectory()
        self.root = _repo(Path(self._dir.name))

    def tearDown(self):
        self._dir.cleanup()

    def test_key_changes_with_wordlist(self):
        before = ui_demo_bin.key(self.root, FLAGS)

        (self.root / "core/members/wordlist/eff_large_wordlist.txt").write_text("abacus\nabdomen\n")

        self.assertNotEqual(before, ui_demo_bin.key(self.root, FLAGS))

    def test_key_changes_with_flags_and_makefile(self):
        before = ui_demo_bin.key(self.root, FLAGS)

        self.assertNotEqual(before, ui_demo_bin.key(self.root, "net-hyper"))
        (self.root / "Makefile").write_text("all:\n\techo\n")
        self.assertNotEqual(before, ui_demo_bin.key(self.root, FLAGS))

    def test_key_ignores_ui_files(self):
        before = ui_demo_bin.key(self.root, FLAGS)

        (self.root / "core/web_gui/ui/index.html").write_text("<p>two</p>")
        (self.root / "core/web_gui/e2e/spec.ts").write_text("two")
        (self.root / "core/NOTES.md").write_text("two")

        self.assertEqual(before, ui_demo_bin.key(self.root, FLAGS))

    def test_copy_is_atomic(self):
        cache = self.root / "cache"
        built = self.root / "built"
        built.write_bytes(b"binary")
        calls = []

        def build():
            calls.append(1)
            return built

        first = ui_demo_bin.ensure(self.root, cache, FLAGS, build)
        second = ui_demo_bin.ensure(self.root, cache, FLAGS, build)

        self.assertEqual((first, second, len(calls)), (first, first, 1))
        self.assertEqual(first.read_bytes(), b"binary")
        self.assertFalse((first.parent / "web_demo.tmp").exists())

    def test_failed_build_leaves_no_binary(self):
        cache = self.root / "cache"

        def build():
            raise RuntimeError("boom")

        with self.assertRaises(RuntimeError):
            ui_demo_bin.ensure(self.root, cache, FLAGS, build)

        self.assertEqual(list(cache.glob("*/web_demo*")), [])

    def test_build_takes_no_compiler_flags_from_the_caller(self):
        parent = {"RUSTFLAGS": "-C prefer-dynamic", "CARGO_ENCODED_RUSTFLAGS": "-C\x1fprefer-dynamic", "PATH": "/bin"}

        env = ui_demo_bin.build_env(parent, Path("/cache"))

        self.assertEqual(env, {"PATH": "/bin", "CARGO_TARGET_DIR": "/cache/target"})


if __name__ == "__main__":
    unittest.main()
