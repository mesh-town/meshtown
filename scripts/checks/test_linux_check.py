"""Tests of linux_check.sh: a fake container command, so no build runs."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "linux_check.sh"
ROOT = Path(__file__).resolve().parents[2]


def head_tree() -> str:
    out = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD^{tree}"], capture_output=True, text=True)
    return out.stdout.strip() or "unknown"


class LinuxCheckFingerprintTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.dir = Path(self._tmp.name)
        self.prints = {}
        for t in ("target", "target-tray"):
            fp = self.dir / t / "debug" / ".fingerprint"
            for name in ("meshtown-core-0a1b", "tun2proxy-2c3d", "tokio-4e5f"):
                (fp / name).mkdir(parents=True)
            self.prints[t] = fp

    def run_check(self):
        env = dict(os.environ, LINUX_CHECK_DIR=str(self.dir), CONTAINER="true")
        done = subprocess.run(["sh", str(SCRIPT)], env=env, capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stderr)

    def left(self, t):
        return sorted(p.name for p in self.prints[t].iterdir())

    def test_new_source_tree_drops_local_crate_fingerprints(self):
        (self.dir / "source-tree").write_text("another-tree\n")
        self.run_check()
        for t in self.prints:
            self.assertEqual(self.left(t), ["tokio-4e5f"], t)
        self.assertEqual((self.dir / "source-tree").read_text().strip(), head_tree())

    def test_same_source_tree_keeps_all_fingerprints(self):
        (self.dir / "source-tree").write_text(head_tree() + "\n")
        self.run_check()
        for t in self.prints:
            self.assertEqual(self.left(t), ["meshtown-core-0a1b", "tokio-4e5f", "tun2proxy-2c3d"], t)


if __name__ == "__main__":
    unittest.main()
