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


class LinuxCheckTestsStepTests(unittest.TestCase):
    def shell_line(self, **extra):
        with tempfile.TemporaryDirectory() as tmp:
            fake = Path(tmp) / "fake-container"
            fake.write_text('#!/bin/sh\nfor a in "$@"; do printf "%s\\n" "$a"; done >"$OUT"\n')
            fake.chmod(0o755)
            out = Path(tmp) / "args"
            env = dict(os.environ, LINUX_CHECK_DIR=str(Path(tmp) / "c"), CONTAINER=str(fake), OUT=str(out))
            env.pop("LINUX_CHECK_TESTS", None)
            env.update(extra)
            done = subprocess.run(["sh", str(SCRIPT)], env=env, capture_output=True, text=True)
            self.assertEqual(done.returncode, 0, done.stderr)
            return out.read_text()

    def test_default_filter_runs_cargo_test(self):
        line = self.shell_line()
        self.assertIn("cargo test --locked", line)
        self.assertIn("limit_unsent_sets_notsent_lowat", line)
        self.assertIn("relayed_dial_tests", line)

    def test_empty_filter_skips_tests(self):
        self.assertNotIn("cargo test", self.shell_line(LINUX_CHECK_TESTS=""))

    def test_given_filter_is_in_the_command(self):
        line = self.shell_line(LINUX_CHECK_TESTS="my_filter_x")
        self.assertIn("cargo test --locked", line)
        self.assertIn("-- my_filter_x", line)
        self.assertNotIn("limit_unsent", line)

    def test_tunnel_run_follows_with_the_tunnel_feature(self):
        line = self.shell_line()
        self.assertIn("--features net-hyper,tunnel --lib -- tunnel::service::linux", line)
        self.assertIn("tunnel::service::real", line)
        self.assertIn("tunnel::dns tunnel::run tunnel::parent tunnel::proc_start commands::vpn", line)
        self.assertIn("--features net-hyper,tunnel --test cli_vpn", line)
        self.assertLess(line.index("--features net-hyper --lib"), line.index("--features net-hyper,tunnel"))

    def test_empty_tunnel_filter_skips_only_the_tunnel_run(self):
        line = self.shell_line(LINUX_CHECK_TUNNEL_TESTS="")
        self.assertIn("--features net-hyper --lib", line)
        self.assertNotIn("net-hyper,tunnel", line)

    def test_empty_filter_skips_the_tunnel_run_too(self):
        self.assertNotIn("net-hyper,tunnel", self.shell_line(LINUX_CHECK_TESTS=""))


if __name__ == "__main__":
    unittest.main()
