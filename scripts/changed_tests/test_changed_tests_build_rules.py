"""Tests for the build-script rules of select() in changed_tests.py: workflow, Android and Linux package build and check script paths."""

import unittest

from changed_tests_fixtures import _sources, changed_tests


class BuildScriptRules(unittest.TestCase):
    def test_workflow_yml_selects_py_only(self):
        sel = changed_tests.select([".github/workflows/build-targets.yml"], _sources())

        self.assertTrue(sel.py)
        self.assertFalse(sel.full)
        self.assertFalse(sel.js)
        self.assertFalse(sel.linux_check)
        self.assertEqual(sel.reasons, [".github/workflows/build-targets.yml → py (build scripts)"])

    def test_linux_build_script_selects_py_only(self):
        sel = changed_tests.select(["platforms/linux/build/keenetic/feed/readme.py"], _sources())

        self.assertTrue(sel.py)
        self.assertFalse(sel.full)
        self.assertFalse(sel.linux_check)

    def test_android_build_script_selects_py_only(self):
        sel = changed_tests.select(["platforms/android/build/sign_apk.sh"], _sources())

        self.assertTrue(sel.py)
        self.assertFalse(sel.android)
        self.assertFalse(sel.full)
        self.assertFalse(sel.linux_check)

    def test_linux_build_readme_is_noop(self):
        sel = changed_tests.select(["platforms/linux/build/openwrt/README.md"], _sources())

        self.assertFalse(sel.py)
        self.assertFalse(sel.full)
        self.assertFalse(sel.js)
        self.assertFalse(sel.linux_check)
        self.assertEqual(sel.reasons, ["platforms/linux/build/openwrt/README.md → no-op (md)"])

    def test_linux_check_script_selects_py_and_linux_check(self):
        sel = changed_tests.select(["scripts/checks/linux_check.sh"], _sources())

        self.assertTrue(sel.py)
        self.assertTrue(sel.linux_check)
        self.assertFalse(sel.full)
        self.assertFalse(sel.js)
        self.assertEqual(
            sel.reasons,
            ["scripts/checks/linux_check.sh → py (build scripts)", "scripts/checks/linux_check.sh → linux-check"],
        )

    def test_other_checks_script_selects_py_only(self):
        sel = changed_tests.select(["scripts/checks/new_check.sh"], _sources())

        self.assertTrue(sel.py)
        self.assertFalse(sel.full)
        self.assertFalse(sel.linux_check)

    def test_linux_crate_source_still_wants_linux_check(self):
        sel = changed_tests.select(["platforms/linux/src/main.rs"], _sources())

        self.assertTrue(sel.linux_check)


if __name__ == "__main__":
    unittest.main()
