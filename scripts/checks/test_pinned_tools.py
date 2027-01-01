"""The build takes other people's code by exact version: actions by commit, ziglang and Gradle by checksum."""

import os
import re
import unittest
from pathlib import Path

from workflow_text import WORKFLOWS, code

ROOT = Path(__file__).resolve().parents[2]
ACTIONS = WORKFLOWS.parent / "actions"
ZIGLANG = WORKFLOWS.parent / "ziglang.txt"
WRAPPER = ROOT / "platforms" / "android" / "gui" / "gradle" / "wrapper" / "gradle-wrapper.properties"
USES = re.compile(r"^\s*(?:- )?uses:\s*(\S+)[ \t]*(.*)$", re.M)
PIP = re.compile(r"\bpip3?\s+install\b.*")


def build_files():
    """Names of the workflow and action files, relative to the workflow folder."""
    found = [p for p in WORKFLOWS.iterdir()] + [p for p in ACTIONS.rglob("*") if p.is_file()]
    return sorted(os.path.relpath(p, WORKFLOWS) for p in found if p.suffix in (".yml", ".yaml"))


def external_actions():
    """(file, reference, trailing comment) of every `uses:` that points outside this repository."""
    return [(name, ref, note) for name in build_files() for ref, note in USES.findall(code(name))
            if not ref.startswith("./")]


class PinnedToolsTests(unittest.TestCase):
    def test_every_action_is_pinned_to_a_commit(self):
        commits = {}
        self.assertTrue(external_actions())
        for name, ref, note in external_actions():
            action, _, commit = ref.partition("@")
            self.assertRegex(commit, r"^[0-9a-f]{40}$", f"{name}: {ref}")
            self.assertRegex(note, r"^# v\d", f"{name}: {ref}")
            commits.setdefault(action, set()).add(commit)
        self.assertEqual({a: c for a, c in commits.items() if len(c) > 1}, {})

    def test_ziglang_is_installed_by_hash(self):
        for name in build_files():
            for command in PIP.findall(code(name)):
                self.assertIn("--require-hashes", command, name)
        self.assertTrue(ZIGLANG.is_file(), ZIGLANG.name)
        self.assertRegex(ZIGLANG.read_text(), r"(?m)^ziglang==[\d.]+[ \t\\\n]+--hash=sha256:[0-9a-f]{64}$")

    def test_gradle_archive_has_a_checksum(self):
        self.assertRegex(WRAPPER.read_text(), r"(?m)^distributionSha256Sum=[0-9a-f]{64}$")


if __name__ == "__main__":
    unittest.main()
