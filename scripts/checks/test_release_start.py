"""Guards on the start of the release run: by hand, on a tag, once.

The two check steps of release.yml run here in bash, with a stub instead of `gh`.
"""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

from workflow_text import code, step_script

VERSION_STEP = "Compare tag and package version"
RELEASED_STEP = "Check that the release does not exist"


class ReleaseStart(unittest.TestCase):
    def test_two_runs_of_one_tag_do_not_overlap(self):
        self.assertRegex(code("release.yml"), r"group: release-\$\{\{ github\.ref \}\}\n  cancel-in-progress: false")

    def test_a_tag_of_the_package_version_passes(self):
        # when
        done, output = run_step(VERSION_STEP, ref="v1.2.3")
        # then
        self.assertEqual((done.returncode, output), (0, "version=1.2.3\n"), done.stderr)

    def test_a_branch_is_refused_even_with_the_name_of_the_version(self):
        done, output = run_step(VERSION_STEP, ref="v1.2.3", ref_type="branch")
        self.assertEqual((done.returncode, output), (1, ""))
        self.assertIn("start this run on a tag", done.stderr)

    def test_a_tag_of_another_version_is_refused(self):
        done, _ = run_step(VERSION_STEP, ref="v1.2.4")
        self.assertEqual(done.returncode, 1)
        self.assertIn("does not match", done.stderr)

    def test_a_new_release_passes(self):
        done, _ = run_step(RELEASED_STEP, gh="echo v1.2.2; echo v1.2.30")
        self.assertEqual(done.returncode, 0, done.stderr)

    def test_a_release_in_either_repository_is_refused(self):
        for repo in ("mesh-town/meshtown", "mesh-town/meshtown-dist"):
            with self.subTest(repo=repo):
                done, _ = run_step(RELEASED_STEP, gh=f'echo v1.2.2; if [ "$4" = {repo} ]; then echo v1.2.3; fi')
                self.assertEqual(done.returncode, 1)
                self.assertIn(f"already released in {repo}\n", done.stderr)

    def test_an_unreadable_release_list_is_refused(self):
        done, _ = run_step(RELEASED_STEP, gh="exit 1")
        self.assertNotEqual(done.returncode, 0)


def run_step(step, ref="v1.2.3", ref_type="tag", gh="exit 1"):
    """Runs a step of release.yml in a directory with version 1.2.3; returns the process and the step output."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "Cargo.toml").write_text('[workspace.package]\nversion = "1.2.3"\n\n[dependencies]\n')
        (root / "output").touch()
        stub = root / "gh"
        stub.write_text(f"#!/bin/bash\n{gh}\n")
        stub.chmod(0o755)
        env = {"PATH": f"{root}:{os.environ['PATH']}", "GITHUB_REF_NAME": ref, "GITHUB_REF_TYPE": ref_type,
               "GITHUB_REPOSITORY": "mesh-town/meshtown", "GITHUB_OUTPUT": str(root / "output")}
        done = subprocess.run(["bash", "-c", step_script("release.yml", step)], cwd=root, env=env,
                              capture_output=True, text=True)
        return done, (root / "output").read_text()


if __name__ == "__main__":
    unittest.main()
