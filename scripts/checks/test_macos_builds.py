"""Guards on the place of the macOS builds and tests in the workflows (the files are read as text).

GitHub cancels a job that gets no macOS runner, and one cancelled job fails the whole run. So the run on every push to main
has no macOS job, and the macOS builds and tests start only by hand.
"""

import re
import unittest

from workflow_text import WORKFLOWS, code, triggers

MANUAL = ("build-macos.yml", "ci-macos.yml", "release.yml")
MACOS_TARGETS = ("aarch64-apple-darwin", "x86_64-apple-darwin")


class MacosBuilds(unittest.TestCase):
    def test_only_manual_workflows_name_a_macos_runner(self):
        # given
        named = {path.name for path in WORKFLOWS.glob("*.yml") if re.search(r"\bmacos-(\d|latest)", code(path.name))}
        # then
        self.assertEqual(named, set(MANUAL))

    def test_macos_workflows_start_only_by_hand(self):
        for name in MANUAL:
            with self.subTest(workflow=name):
                self.assertEqual(triggers(code(name)), ["workflow_dispatch"])

    def test_push_runs_do_not_call_the_manual_workflows(self):
        for name in ("build.yml", "ci.yml"):
            with self.subTest(workflow=name):
                self.assertIn("push", triggers(code(name)))
                self.assertNotRegex(code(name), r"-macos\.yml|apple-darwin")

    def test_ci_tests_linux_and_windows_with_the_shared_steps(self):
        self.assertIn("""systems: '["ubuntu-latest", "windows-latest"]'""", code("ci.yml"))
        for name in ("ci.yml", "ci-macos.yml"):
            with self.subTest(workflow=name):
                self.assertIn("uses: ./.github/workflows/test-systems.yml", code(name))

    def test_manual_build_and_release_have_both_macos_targets(self):
        for name in ("build-macos.yml", "release.yml"):
            for target in MACOS_TARGETS:
                with self.subTest(workflow=name, target=target):
                    self.assertIn(f'"{target}"', code(name))

    def test_push_build_keeps_the_targets_of_the_feed_and_the_image(self):
        # given
        text = code("build.yml")
        # then
        for arch in ("x86_64", "aarch64", "armv7", "mipsel", "mips"):
            with self.subTest(arch=arch):
                self.assertRegex(text, rf'"target": "{arch}-unknown-linux-musl')


if __name__ == "__main__":
    unittest.main()
