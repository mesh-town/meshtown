"""Guards on the workflows that build and publish the container image (the files are read as text).

Publishing needs the binaries of a release and an explicit push; the reusable workflow asks for no permissions of its own, so
a dry run called with fewer rights still starts.
"""

import re
import unittest

from workflow_text import code, jobs, steps, trigger_block


class Publishing(unittest.TestCase):
    def test_publish_steps_are_guarded(self):
        image = image_steps()
        for marker in ("skopeo login", "docker://", "gh release upload"):
            with self.subTest(marker=marker):
                # given
                publishing = [s for s in image if marker in s.script]
                # then
                self.assertTrue(publishing, f"no step runs '{marker}'")
                for step in publishing:
                    self.assertIn("inputs.push", step.condition, f"{step.name}: runs without the push input")
                    self.assertRegex(step.condition, r"&&\s*!\s*inputs\.from_artifacts",
                                     f"{step.name}: publishes binaries that are not from a release")

    def test_reusable_workflow_asks_no_permissions(self):
        # given
        text = code("container-image.yml")
        # then
        self.assertNotRegex(text, r"(?m)^\s*permissions\s*:", "a called workflow cannot ask for more than its caller grants")

    def test_dispatch_cannot_publish(self):
        self.assertIn("push", inputs("workflow_call"))
        self.assertNotIn("push", inputs("workflow_dispatch"))
        self.assertIn("tag", inputs("workflow_dispatch"))


class Downloads(unittest.TestCase):
    def test_download_steps_follow_from_artifacts(self):
        # given
        image = image_steps()
        artifact = [s for s in image if "download-artifact" in s.text]
        release = [s for s in image if "gh release download" in s.script]
        # then
        self.assertEqual((len(artifact), len(release)), (1, 1), "one step per source")
        self.assertIn("inputs.from_artifacts", artifact[0].condition)
        self.assertNotIn("!", artifact[0].condition.replace("!=", ""), "artifacts are used when from_artifacts is true")
        self.assertRegex(release[0].condition, r"!\s*inputs\.from_artifacts")
        self.assertIn("check_sums.py", release[0].script, "a downloaded archive must be checked against SHA256SUMS")


class Callers(unittest.TestCase):
    def test_callers_grant_only_what_they_need(self):
        # given
        release = jobs("release.yml")["container-image"]
        build = jobs("build.yml")["container"]
        # then
        self.assertRegex(release, r"packages:\s*write")
        self.assertRegex(release, r"contents:\s*read")
        self.assertRegex(release, r"push:\s*true")
        self.assertIn("./.github/workflows/container-image.yml", release)
        self.assertRegex(build, r"push:\s*false")
        self.assertRegex(build, r"contents:\s*read")
        self.assertNotRegex(build, r"packages\s*:", "a dry run must not ask to write packages")
        self.assertRegex(build, r"from_artifacts:\s*true")
        self.assertIn("./.github/workflows/container-image.yml", build)

    def test_manual_run_publishes_only_the_latest_release(self):
        # given
        manual = jobs("dist-from-release.yml")
        # then
        self.assertRegex(manual["check-release"], r'"\$TAG" != "\$latest"')
        for job in ("android", "flatpak", "dist", "container-image"):
            with self.subTest(job=job):
                self.assertRegex(manual[job], r"needs:.*check-release", f"{job}: runs without the check")
        self.assertRegex(manual["dist"], r"needs\.check-release\.result == 'success'")

    def test_both_callers_share_the_dist_job(self):
        # given
        release = jobs("release.yml")["dist"]
        manual = jobs("dist-from-release.yml")["dist"]
        # then
        self.assertIn("./.github/workflows/dist.yml", release)
        self.assertIn("./.github/workflows/dist.yml", manual)
        self.assertNotIn("from_release", release, "the release run publishes the files it has built")
        self.assertRegex(manual, r"from_release:\s*true")


def image_steps():
    return steps(jobs("container-image.yml")["image"])


def inputs(trigger):
    """Names of the inputs that a trigger of container-image.yml declares."""
    return re.findall(r"^      ([\w-]+):$", trigger_block("container-image.yml", trigger, "inputs"), re.M)


if __name__ == "__main__":
    unittest.main()
