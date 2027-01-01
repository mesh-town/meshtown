"""Guards on the Android APK: the job that builds gets no key, the job that signs runs no build.

The signing step of android.yml and build.sh run here in bash, with stubs instead of the signing script and the tools.
"""

import os
import re
import shutil
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

from workflow_text import WORKFLOWS, code, jobs, step_script, triggers

BUILD_SH = Path(__file__).resolve().parents[2] / "platforms" / "android" / "build" / "build.sh"
RELEASE_CALLERS = ("release.yml", "dist-from-release.yml")
SIGN_SH = BUILD_SH.with_name("sign_apk.sh")
KEY_NAMES = ("ANDROID_KEYSTORE_B64", "ANDROID_KEYSTORE_PASS", "ANDROID_KEY_ALIAS")


class SigningJob(unittest.TestCase):
    def test_no_secret_goes_to_github_env(self):
        for path in sorted(WORKFLOWS.glob("*.yml")):
            for job, text in jobs(path.name).items():
                if "secrets." not in text:
                    continue
                written = [line.strip() for line in text.splitlines() if "GITHUB_ENV" in line]
                with self.subTest(workflow=path.name, job=job):
                    # REAL_KEYS is a flag, not a secret.
                    self.assertEqual([w for w in written if w != 'echo "REAL_KEYS=1" >> "$GITHUB_ENV"'], [])

    def test_trial_build_gets_no_secrets(self):
        self.assertNotIn("secrets", jobs("build.yml")["android"])
        self.assertNotIn("sign:", jobs("build.yml")["android"])
        self.assertIn("    if: ${{ inputs.sign || inputs.publish }}\n", jobs("android.yml")["sign"])
        head = code("android.yml").split("\njobs:\n")[0]
        off_by_default = re.findall(r"      sign:\n(?:        (?!default).*\n)*        default: false\n", head)
        self.assertEqual(len(off_by_default), len(triggers(head)))

    def test_release_runs_ask_for_a_signature_and_name_the_key(self):
        for caller in RELEASE_CALLERS:
            android = jobs(caller)["android"]
            with self.subTest(caller=caller):
                self.assertIn("      sign: true\n", android)
                self.assertNotIn("inherit", android)
                for key in KEY_NAMES:
                    self.assertIn(f"      {key}: ${{{{ secrets.{key} }}}}", android)

    def test_called_workflow_declares_its_secrets(self):
        head = code("android.yml").split("\njobs:\n")[0]
        for key in KEY_NAMES + ("DIST_DEPLOY_KEY",):
            self.assertIn(f"      {key}:\n        required: false\n", head)

    def test_signing_job_runs_no_build_code(self):
        sign = jobs("android.yml")["sign"]
        used = [line.split("uses:")[1].split("@")[0].strip() for line in sign.splitlines() if "uses:" in line]
        self.assertEqual(used, ["actions/checkout", "actions/download-artifact", "actions/upload-artifact"])
        for word in ("cargo", "gradlew", "cache", "ref:"):
            self.assertNotIn(word, sign)
        self.assertIn("    timeout-minutes: 10\n", sign)
        self.assertIn("    needs: apk\n", sign)
        self.assertIn("name: android-apk-unsigned\n          path: unsigned\n", sign)
        self.assertIn("name: android-apk\n          path: signed\n", sign)

    def test_only_the_signing_job_sees_the_android_key(self):
        text = code("android.yml")
        seen = {job for job, body in jobs("android.yml").items() if "secrets.ANDROID_" in body}
        self.assertEqual(seen, {"sign"})
        self.assertEqual(text.count("secrets.ANDROID_"), jobs("android.yml")["sign"].count("secrets.ANDROID_"))

    def test_build_job_hands_over_only_the_unsigned_apk(self):
        apk = jobs("android.yml")["apk"]
        self.assertIn('MESHTOWN_ANDROID_UNSIGNED: "1"', apk)
        self.assertIn("name: android-apk-unsigned\n          path: dist/android/*.apk\n", apk)

    def test_dist_waits_for_the_signature(self):
        self.assertIn("    needs: sign\n", jobs("android.yml")["dist"])

    def test_signing_step_gets_the_key_and_the_script(self):
        sign = jobs("android.yml")["sign"]
        for name, key in zip(("KEYSTORE_B64", "MESHTOWN_ANDROID_KEYSTORE_PASS", "MESHTOWN_ANDROID_KEY_ALIAS"), KEY_NAMES):
            self.assertIn(f"          {name}: ${{{{ secrets.{key} }}}}\n", sign)
        self.assertTrue(os.access(SIGN_SH, os.X_OK), "the step runs the script directly")

    def test_signing_step_removes_the_keystore(self):
        for code_of_stub in (0, 1):
            with self.subTest(stub=code_of_stub), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                done = run_signing_step(root, code_of_stub)
                self.assertEqual(done.returncode, code_of_stub, done.stderr)
                self.assertEqual((root / "seen").read_text(), "600 key unsigned signed\n")
                self.assertFalse((root / "runner" / "release.keystore").exists())
                self.assertEqual((root / "signed" / "signed.txt").exists(), code_of_stub == 0)
                self.assertEqual((root / "signed" / "SHA256SUMS").exists(), code_of_stub == 0)


class BuildModes(unittest.TestCase):
    def test_unsigned_build_drops_the_key(self):
        done, seen, built = run_build({"MESHTOWN_ANDROID_UNSIGNED": "1", **key_env()})
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(seen, "assembleRelease key=\n")
        self.assertEqual(built, ["meshtown-1.2.3-unsigned.apk"])

    def test_a_key_gives_a_release_signed_apk(self):
        done, seen, built = run_build(key_env())
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual((seen, built), ("assembleRelease key=storepassaliaskeypass\n", ["meshtown-1.2.3.apk"]))

    def test_no_key_gives_a_debug_apk(self):
        done, seen, built = run_build({})
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual((seen, built), ("assembleDebug key=\n", ["meshtown-1.2.3-debug.apk"]))


def run_signing_step(root, stub_code):
    """Runs the signing step of android.yml in `root`; the stub script records the keystore (mode, content) and its arguments."""
    script = root / "platforms" / "android" / "build" / "sign_apk.sh"
    executable(script, f'''#!/usr/bin/env python3
import os, pathlib, stat, sys
store = pathlib.Path(os.environ["MESHTOWN_ANDROID_KEYSTORE"])
pathlib.Path("seen").write_text(f"{{stat.S_IMODE(store.stat().st_mode):o}} {{store.read_text()}} {{' '.join(sys.argv[1:])}}\\n")
if {stub_code}:
    sys.exit({stub_code})
pathlib.Path(sys.argv[2]).mkdir()
pathlib.Path(sys.argv[2], "meshtown-1.2.3.apk").write_text("apk")
''')
    (root / "runner").mkdir()
    env = {"PATH": os.environ["PATH"], "RUNNER_TEMP": str(root / "runner"), "KEYSTORE_B64": "a2V5",
           "MESHTOWN_ANDROID_KEYSTORE_PASS": "pass", "MESHTOWN_ANDROID_KEY_ALIAS": "alias"}
    return subprocess.run(["bash", "-c", step_script("android.yml", "Sign the APK")], cwd=root, env=env,
                          capture_output=True, text=True)


def key_env():
    names = {"KEYSTORE": "store", "KEYSTORE_PASS": "pass", "KEY_ALIAS": "alias", "KEY_PASS": "keypass"}
    return {f"MESHTOWN_ANDROID_{name}": value for name, value in names.items()}


def run_build(extra_env):
    """Runs a copy of build.sh with stubs; returns the process, what Gradle saw and the names of the APK files."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "Cargo.toml").write_text('version = "1.2.3"\n')
        copy = root / "platforms" / "android" / "build" / "build.sh"
        copy.parent.mkdir(parents=True)
        shutil.copy(BUILD_SH, copy)
        (root / "t2p" / ".git").mkdir(parents=True)
        executable(root / "bin" / "git", "#!/bin/bash\n")
        executable(root / "bin" / "cargo", """#!/bin/bash
for triple in aarch64-linux-android armv7-linux-androideabi; do
  mkdir -p "$CARGO_TARGET_DIR/$triple/release"
  touch "$CARGO_TARGET_DIR/$triple/release/meshtown" "$CARGO_TARGET_DIR/$triple/release/libtun2proxy.so"
done
""")
        # Like Gradle: a release build with a key in the environment writes the signed file name.
        executable(copy.parent.parent / "gui" / "gradlew", """#!/bin/bash
task="${!#}"
key="${MESHTOWN_ANDROID_KEYSTORE_PASS:-}${MESHTOWN_ANDROID_KEY_ALIAS:-}${MESHTOWN_ANDROID_KEY_PASS:-}"
echo "$task key=${MESHTOWN_ANDROID_KEYSTORE:-}$key" > "$SEEN"
case "$task:${MESHTOWN_ANDROID_KEYSTORE:-}" in
  assembleDebug:*) out=debug/app-debug.apk ;;
  assembleRelease:) out=release/app-release-unsigned.apk ;;
  *) out=release/app-release.apk ;;
esac
mkdir -p "app/build/outputs/apk/$(dirname "$out")"
touch "app/build/outputs/apk/$out"
""")
        env = {"PATH": f"{root / 'bin'}:{os.environ['PATH']}", "HOME": str(root / "home"), "SEEN": str(root / "seen"),
               "ANDROID_HOME": str(root / "sdk"), "TUN2PROXY_SRC_DIR": str(root / "t2p"), **extra_env}
        done = subprocess.run(["bash", str(copy)], env=env, capture_output=True, text=True)
        seen = (root / "seen").read_text() if (root / "seen").exists() else ""
        return done, seen, sorted(p.name for p in (root / "dist" / "android").glob("*.apk"))


def executable(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    path.chmod(path.stat().st_mode | stat.S_IXUSR)


if __name__ == "__main__":
    unittest.main()
