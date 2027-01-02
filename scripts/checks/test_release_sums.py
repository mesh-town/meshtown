"""Guards on the files of a release: a workflow that downloads them compares them with the sum of the build.

The download steps and the checksum step run here in bash, with a stub instead of `gh`.
"""

import re
import tempfile
import unittest
from pathlib import Path

from workflow_fixtures import executable, run_step, sum_of
from workflow_text import jobs, step_env, trigger_block

SCRIPTS = Path(__file__).resolve().parents[1]
DIST_STEP = ("dist.yml", "Download the files of the release")
DOWNLOADS = (DIST_STEP, *((f"{name}.yml", "Download the release binaries")
                          for name in ("openwrt-feed", "keenetic-feed", "container-image")))
ARCHIVE = "meshtown-cli-1.2.3-x86_64-unknown-linux-musl.tar.gz"
BUILT = {ARCHIVE: "cli", "MeshTown-macos-arm64-1.2.3.zip": "mac", "meshtown-setup-1.2.3.exe": "setup"}
MANUAL = ("dist-from-release.yml", "openwrt-feed.yml", "keenetic-feed.yml", "container-image.yml")


class Downloads(unittest.TestCase):
    def test_untouched_release_passes(self):
        for workflow, step in DOWNLOADS:
            with self.subTest(workflow=workflow):
                done, args = run_download(workflow, step, BUILT, sum_of(listing(BUILT)))
                self.assertEqual(done.returncode, 0, done.stderr)
                self.assertEqual(args[:3], ["release", "download", "v1.2.3"])
                patterns = [args[i + 1] for i, arg in enumerate(args) if arg == "--pattern"]
                self.assertIn("SHA256SUMS", patterns)
                if workflow == "dist.yml":
                    self.assertEqual(patterns, ["*.tar.gz", "*.zip", "*.exe", "SHA256SUMS"])

    def test_replaced_release_is_refused(self):
        replaced = {**BUILT, ARCHIVE: "another"}
        for workflow, step in DOWNLOADS:
            with self.subTest(workflow=workflow):
                done, _ = run_download(workflow, step, replaced, sum_of(listing(BUILT)))
                self.assertEqual(done.returncode, 1, done.stderr)
                self.assertIn("SHA256SUMS is not the file of this build", done.stderr)


class TheSumOfTheBuild(unittest.TestCase):
    def test_checksum_step_gives_the_sum_of_its_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write(root, BUILT)
            env = {"VERSION": "1.2.3", "GITHUB_OUTPUT": str(root / "output")}
            done = run_step(root, "release.yml", "Checksums", env, job="dist-release")
            self.assertEqual(done.returncode, 0, done.stderr)
            line = f"sums_sha256={sum_of((root / 'SHA256SUMS').read_text())}\n"
            self.assertEqual((root / "output").read_text(), line)
            self.assertTrue(done.stdout.endswith(line), done.stdout)

    def test_release_run_passes_the_sums_it_has_built(self):
        release = jobs("release.yml")
        self.assertIn("      sums_sha256: ${{ steps.sums.outputs.sums_sha256 }}\n", release["dist-release"])
        self.assertIn("      - name: Checksums\n        id: sums\n", release["dist-release"])
        for job in ("openwrt-feed", "keenetic-feed", "container-image"):
            with self.subTest(job=job):
                self.assertIn("      sums_sha256: ${{ needs.dist-release.outputs.sums_sha256 }}\n", release[job])
        self.assertNotIn("from_release", release["dist"])

    def test_manual_run_passes_the_sums_on(self):
        manual = jobs("dist-from-release.yml")
        for job in ("dist", "container-image"):
            with self.subTest(job=job):
                self.assertIn("      sums_sha256: ${{ inputs.sums_sha256 }}\n", manual[job])

    def test_manual_runs_require_the_sums(self):
        for workflow in MANUAL:
            with self.subTest(workflow=workflow):
                self.assertEqual(required(workflow, "workflow_dispatch"), "true")
        self.assertEqual(required("keenetic-feed.yml", "workflow_call"), "true")
        for workflow in ("dist.yml", "openwrt-feed.yml", "container-image.yml"):
            with self.subTest(called=workflow):
                self.assertEqual(required(workflow, "workflow_call"), "false")


def required(workflow, trigger):
    """The `required:` value of the input sums_sha256 of a trigger."""
    block = trigger_block(workflow, trigger, "inputs")
    return re.search(r"^      sums_sha256:\n(?:        .*\n)*?        required: (\w+)$", block, re.M).group(1)


def listing(files):
    return "".join(f"{sum_of(text)}  {name}\n" for name, text in files.items())


def write(folder, files):
    for name, text in files.items():
        (folder / name).write_text(text)


def run_download(workflow, step, files, number):
    """Runs a download step against a release with `files`; returns the process and the arguments of `gh`."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "scripts").symlink_to(SCRIPTS)
        release = root / "release"
        release.mkdir()
        write(release, {**files, "SHA256SUMS": listing(files)})
        executable(root / "bin" / "gh", '''#!/bin/bash
printf '%s\\n' "$@" > args
while [ "$1" != --dir ]; do shift; done
mkdir -p "$2" && cp release/* "$2"
''')
        values = {"${{ inputs.sums_sha256 }}": number, "${{ inputs.tag }}": "v1.2.3",
                  "${{ github.token }}": "token", "${{ inputs.release_repo || github.repository }}": "owner/releases"}
        env = {name: values[value] for name, value in step_env(workflow, step).items()}
        done = run_step(root, workflow, step, {**env, "VERSION": "1.2.3"})
        return done, (root / "args").read_text().splitlines()


if __name__ == "__main__":
    unittest.main()
