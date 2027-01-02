"""Guards on the start of the release run: by hand, on a tag, once.

The two check steps of release.yml run here in bash, with a stub instead of `gh`.
"""

import tempfile
import unittest
from pathlib import Path

from workflow_fixtures import executable, run_step
from workflow_text import code

VERSION_STEP = "Compare tag and package version"
RELEASED_STEP = "Check that the release does not exist"


class ReleaseStart(unittest.TestCase):
    def test_two_runs_of_one_tag_do_not_overlap(self):
        self.assertRegex(code("release.yml"), r"group: release-\$\{\{ github\.ref \}\}\n  cancel-in-progress: false")

    def test_a_tag_of_the_package_version_passes(self):
        # when
        done, output = run_check(VERSION_STEP, ref="v1.2.3")
        # then
        self.assertEqual((done.returncode, output), (0, "version=1.2.3\n"), done.stderr)

    def test_a_branch_is_refused_even_with_the_name_of_the_version(self):
        done, output = run_check(VERSION_STEP, ref="v1.2.3", ref_type="branch")
        self.assertEqual((done.returncode, output), (1, ""))
        self.assertIn("start this run on a tag", done.stderr)

    def test_a_tag_of_another_version_is_refused(self):
        done, _ = run_check(VERSION_STEP, ref="v1.2.4")
        self.assertEqual(done.returncode, 1)
        self.assertIn("does not match", done.stderr)

    def test_a_new_release_passes(self):
        done, _ = run_check(RELEASED_STEP, gh="echo v1.2.2; echo v1.2.30")
        self.assertEqual(done.returncode, 0, done.stderr)

    def test_a_release_in_either_repository_is_refused(self):
        for repo in ("mesh-town/meshtown", "mesh-town/meshtown-dist"):
            with self.subTest(repo=repo):
                done, _ = run_check(RELEASED_STEP, gh=f'echo v1.2.2; if [ "$4" = {repo} ]; then echo v1.2.3; fi')
                self.assertEqual(done.returncode, 1)
                self.assertIn(f"already released in {repo}\n", done.stderr)

    def test_an_unreadable_release_list_is_refused(self):
        done, _ = run_check(RELEASED_STEP, gh="exit 1")
        self.assertNotEqual(done.returncode, 0)


def run_check(step, ref="v1.2.3", ref_type="tag", gh="exit 1"):
    """Runs a step of release.yml in a directory with version 1.2.3; returns the process and the step output."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "Cargo.toml").write_text('[workspace.package]\nversion = "1.2.3"\n\n[dependencies]\n')
        (root / "output").touch()
        executable(root / "bin" / "gh", f"#!/bin/bash\n{gh}\n")
        env = {"GITHUB_REF_NAME": ref, "GITHUB_REF_TYPE": ref_type,
               "GITHUB_REPOSITORY": "mesh-town/meshtown", "GITHUB_OUTPUT": str(root / "output")}
        done = run_step(root, "release.yml", step, env)
        return done, (root / "output").read_text()


if __name__ == "__main__":
    unittest.main()
