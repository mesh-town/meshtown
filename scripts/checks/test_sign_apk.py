"""sign_apk.sh signs one unsigned release APK and keeps it only when every check passes.

`apksigner` and `zipalign` are stubs in a temporary Android SDK.
"""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[2] / "platforms" / "android" / "build" / "sign_apk.sh"
CERTIFICATE = "a46792c056b29a1a276ac12b5ab6607f3869b4411b125a425ae640db51ee9625"
OTHER = "0" * 64
LINE = f"Signer #1 certificate SHA-256 digest: {CERTIFICATE}"
UNSIGNED = "meshtown-1.2.3-unsigned.apk"

APKSIGNER = """#!/bin/bash
echo "apksigner $*" >> "$LOG"
if [ "$1" = verify ]; then
  echo "$REPORT"
  exit "${VERIFY_CODE:-0}"
fi
echo "passwords $MESHTOWN_ANDROID_KEYSTORE_PASS $MESHTOWN_ANDROID_KEY_PASS" >> "$PASSWORDS"
while [ "$1" != --out ]; do shift; done
echo signed > "$2"
"""
ZIPALIGN = """#!/bin/bash
echo "zipalign $*" >> "$LOG"
exit "${ALIGN_CODE:-0}"
"""


class SignApk(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        # 9.0.0 sorts last as text, but it is not the latest version.
        for version, signer, aligner in (("9.0.0", "#!/bin/bash\nexit 9\n", "#!/bin/bash\nexit 9\n"),
                                         ("36.0.0", APKSIGNER, ZIPALIGN)):
            tools = self.root / "sdk" / "build-tools" / version
            tools.mkdir(parents=True)
            for name, text in (("apksigner", signer), ("zipalign", aligner)):
                (tools / name).write_text(text)
                (tools / name).chmod(0o755)
        (self.root / "store").write_text("key")
        (self.root / "in").mkdir()

    def sign(self, apks=(UNSIGNED,), args=None, **extra):
        for name in apks:
            (self.root / "in" / name).write_text("apk")
        env = {"PATH": os.environ["PATH"], "ANDROID_HOME": str(self.root / "sdk"), "TMPDIR": str(self.root),
               "LOG": str(self.root / "log"), "PASSWORDS": str(self.root / "passwords"), "REPORT": LINE,
               "MESHTOWN_ANDROID_KEYSTORE": str(self.root / "store"), "MESHTOWN_ANDROID_KEYSTORE_PASS": "s3cret",
               "MESHTOWN_ANDROID_KEY_ALIAS": "alias", **extra}
        args = [str(self.root / "in"), str(self.root / "out")] if args is None else args
        return subprocess.run(["bash", str(SCRIPT), *args], env=env, capture_output=True, text=True)

    def log(self):
        path = self.root / "log"
        return path.read_text() if path.exists() else ""

    def outputs(self):
        return sorted(p.name for p in (self.root / "out").glob("*"))

    def assert_refused(self, done):
        self.assertNotEqual(done.returncode, 0, done.stdout)
        self.assertEqual(self.outputs(), [])

    def test_the_signed_apk_takes_the_version_name(self):
        done = self.sign()
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(self.outputs(), ["meshtown-1.2.3.apk"])
        self.assertRegex(self.log(), r"zipalign -c -P 16 4 \S+signed\.apk\n")
        self.assertRegex(self.log(), r"apksigner verify --print-certs \S+signed\.apk\n")

    def test_password_is_not_an_argument(self):
        done = self.sign()
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertNotIn("s3cret", self.log())
        self.assertIn("--ks-pass env:MESHTOWN_ANDROID_KEYSTORE_PASS --key-pass env:MESHTOWN_ANDROID_KEY_PASS", self.log())
        for scheme, value in (("v1", "false"), ("v2", "true"), ("v3", "false"), ("v4", "false")):
            self.assertIn(f"--{scheme}-signing-enabled {value}", self.log())
        self.assertEqual((self.root / "passwords").read_text(), "passwords s3cret s3cret\n")

    def test_a_key_password_of_its_own_is_used(self):
        self.sign(MESHTOWN_ANDROID_KEY_PASS="other")
        self.assertEqual((self.root / "passwords").read_text(), "passwords s3cret other\n")

    def test_another_certificate_is_refused(self):
        other = f"Signer #1 certificate SHA-256 digest: {OTHER}"
        for report in (other, f"{LINE}\n{other}", f"{other}\n{LINE}"):
            with self.subTest(report=report):
                self.assert_refused(self.sign(REPORT=report))

    def test_both_forms_of_the_certificate_line_are_read(self):
        for report in (LINE, f"V2 Signer: certificate SHA-256 digest: {CERTIFICATE}"):
            with self.subTest(report=report):
                self.assertEqual(self.sign(REPORT=report).returncode, 0)

    def test_a_report_without_a_certificate_is_refused(self):
        self.assert_refused(self.sign(REPORT=f"Signer #1 public key SHA-256 digest: {CERTIFICATE}"))

    def test_only_one_unsigned_apk_is_accepted(self):
        for apks in ((), ("meshtown-1.2.3-debug.apk",), ("meshtown-1.2.3.apk",), ("x-meshtown-1.2.3-unsigned.apk",),
                     (UNSIGNED, "meshtown-1.2.4-unsigned.apk")):
            with self.subTest(apks=apks):
                for old in (self.root / "in").iterdir():
                    old.unlink()
                self.assert_refused(self.sign(apks))
                self.assertEqual(self.log(), "")

    def test_missing_key_is_refused(self):
        (self.root / "empty").touch()
        cases = [("MESHTOWN_ANDROID_KEYSTORE", ""), ("MESHTOWN_ANDROID_KEYSTORE", str(self.root / "empty")),
                 ("MESHTOWN_ANDROID_KEYSTORE_PASS", ""), ("MESHTOWN_ANDROID_KEY_ALIAS", "")]
        for name, value in cases:
            with self.subTest(name=name, value=value):
                self.assert_refused(self.sign(**{name: value}))
                self.assertEqual(self.log(), "")

    def test_failed_alignment_or_verify_leaves_no_file(self):
        for name in ("ALIGN_CODE", "VERIFY_CODE"):
            with self.subTest(name=name):
                self.assert_refused(self.sign(**{name: "1"}))

    def test_missing_build_tools_are_refused(self):
        done = self.sign(ANDROID_HOME=str(self.root / "no-sdk"))
        self.assert_refused(done)
        self.assertIn("no build-tools", done.stderr)

    def test_wrong_number_of_arguments_is_refused(self):
        done = self.sign(args=[str(self.root / "in")])
        self.assert_refused(done)
        self.assertIn("usage:", done.stderr)


if __name__ == "__main__":
    unittest.main()
