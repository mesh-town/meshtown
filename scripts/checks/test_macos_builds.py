"""Guards on the place of the macOS builds in the workflows (the files are read as text).

GitHub cancels a job that gets no macOS runner, and one cancelled job fails the whole run. So the run on every push to main
has no macOS job, and the macOS builds start only by hand.
"""

import re
import unittest
from pathlib import Path

WORKFLOWS = Path(__file__).resolve().parents[2] / ".github" / "workflows"
MACOS_TARGETS = ("aarch64-apple-darwin", "x86_64-apple-darwin")


class MacosBuilds(unittest.TestCase):
    def test_push_build_has_no_macos_job(self):
        # given
        text = code("build.yml")
        # then
        self.assertIn("push", triggers(text))
        self.assertNotRegex(text, r"macos-|apple-darwin")

    def test_macos_build_starts_only_by_hand(self):
        self.assertEqual(triggers(code("build-macos.yml")), ["workflow_dispatch"])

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


def code(name):
    lines = (WORKFLOWS / name).read_text().splitlines()
    return "\n".join(line for line in lines if not line.lstrip().startswith("#"))


def triggers(text):
    """Names of the events under the `on:` key."""
    block = re.search(r"^on:\n((?:[ ].*\n|\n)*)", text, re.M).group(1)
    return re.findall(r"^  ([a-z_]+):", block, re.M)


if __name__ == "__main__":
    unittest.main()
