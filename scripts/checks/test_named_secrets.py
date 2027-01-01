"""Guards on the secrets of the called workflows: each call names them, each called workflow declares them."""

import re
import unittest

from workflow_text import WORKFLOWS, code, local_calls

ANDROID = {"ANDROID_KEYSTORE_B64", "ANDROID_KEYSTORE_PASS", "ANDROID_KEY_ALIAS"}
DIST = {"DIST_DEPLOY_KEY", "DIST_APT_KEY"}
IMAGE = {"DIST_TOKEN"}
# The secrets of each call. A call that is not here gets none.
SECRETS_OF_CALL = {
    ("release.yml", "openwrt-feed"): {"OPENWRT_USIGN_KEY", "OPENWRT_APK_KEY", "OPENWRT_DEPLOY_KEY"},
    ("release.yml", "keenetic-feed"): {"KEENETIC_DEPLOY_KEY"},
    ("release.yml", "container-image"): IMAGE,
    ("release.yml", "android"): ANDROID,
    ("release.yml", "dist"): DIST,
    ("dist-from-release.yml", "android"): ANDROID,
    ("dist-from-release.yml", "dist"): DIST,
    ("dist-from-release.yml", "container-image"): IMAGE,
}


def passed(job_text):
    """The lines under `secrets:` of a calling job."""
    block = re.search(r"^    secrets:(.*)\n((?:      .*\n?)*)", job_text, re.M)
    if not block:
        return []
    return [block.group(1).strip()] if block.group(1).strip() else block.group(2).splitlines()


def declared(name):
    """Names of the optional secrets under `workflow_call:`."""
    call = re.search(r"^  workflow_call:\n((?:    .*\n|\n)*)", code(name) + "\n", re.M).group(1)
    block = re.search(r"^    secrets:\n((?:      .*\n)*)", call, re.M)
    return set(re.findall(r"^      (\w+):\n        required: false$", block.group(1), re.M)) if block else set()


class NamedSecrets(unittest.TestCase):
    def test_secrets_are_named_not_inherited(self):
        for path in sorted(WORKFLOWS.glob("*.yml")):
            with self.subTest(workflow=path.name):
                self.assertNotIn("inherit", code(path.name))

    def test_each_call_passes_exactly_its_secrets(self):
        seen = set()
        for caller, job, _, text in local_calls():
            names = SECRETS_OF_CALL.get((caller, job), set())
            seen.add((caller, job))
            with self.subTest(caller=caller, job=job):
                self.assertEqual(sorted(passed(text)), sorted(f"      {n}: ${{{{ secrets.{n} }}}}" for n in names))
        self.assertLessEqual(set(SECRETS_OF_CALL), seen)

    def test_called_workflow_declares_every_secret(self):
        for caller, job, called, _ in local_calls():
            read = set(re.findall(r"secrets\.(\w+)", code(called)))
            with self.subTest(caller=caller, job=job, called=called):
                self.assertLessEqual(read | SECRETS_OF_CALL.get((caller, job), set()), declared(called))


if __name__ == "__main__":
    unittest.main()
