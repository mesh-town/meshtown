"""Tests for the platform-crate and make-check selection in scripts/changed_tests/changed_tests.py.

Shared helpers are in changed_tests_fixtures.py (see its docstring).
"""

import os
import unittest
from unittest import mock

from changed_tests_fixtures import _sources, changed_tests


class SelectChecks(unittest.TestCase):
    """select() — `linux-check` and `features-check` by path and by cfg text of the changed file."""

    def _sel(self, path, text=""):
        src = _sources()
        src.texts[path] = text
        return changed_tests.select([path], src)

    def test_linux_platform_crate_and_manifests_select_linux_check(self):
        for path in ("platforms/linux/gui/tray.rs", "Cargo.lock", "Cargo.toml", "core/Cargo.toml"):
            with self.subTest(path=path):
                self.assertTrue(self._sel(path).linux_check)

    def test_rs_with_target_os_linux_selects_linux_check(self):
        sel = self._sel("core/transport/net/x.rs", '#[cfg(target_os = "linux")]\nfn f() {}\n')

        self.assertTrue(sel.linux_check)
        self.assertIn("core/transport/net/x.rs → linux-check", sel.reasons)

    def test_plain_rs_and_other_os_do_not_select_linux_check(self):
        self.assertFalse(self._sel("core/clock.rs", "fn f() {}\n").linux_check)
        self.assertFalse(self._sel("core/clock.rs", '#[cfg(target_os = "macos")]\nfn f() {}\n').linux_check)
        self.assertFalse(self._sel("README.md", 'target_os = "linux"').linux_check)

    def test_cfg_feature_and_core_manifest_select_features_check(self):
        self.assertTrue(self._sel("core/clock.rs", '#[cfg(feature = "gui")]\nfn f() {}\n').features_check)
        self.assertTrue(self._sel("core/clock.rs", '#[cfg(not(feature = "gui"))]\nfn f() {}\n').features_check)
        self.assertTrue(self._sel("core/Cargo.toml").features_check)

    def test_lock_file_and_audit_settings_select_audit(self):
        self.assertTrue(self._sel("Cargo.lock").audit)
        self.assertFalse(self._sel("core/clock.rs").audit)
        settings = self._sel(".cargo/audit.toml")
        self.assertEqual(changed_tests.commands(settings), [["make", "audit"]])

    def test_third_party_selects_fork_tests(self):
        self.assertTrue(self._sel("third_party/tun2proxy/src/router.rs").fork_tests)
        self.assertFalse(self._sel("core/clock.rs").fork_tests)
        sel = changed_tests.Selection(fork_tests=True)
        self.assertIn(["make", "test-fork"], changed_tests.commands(sel))

    def test_plain_rs_does_not_select_features_check(self):
        self.assertFalse(self._sel("core/clock.rs", "fn f() { let feature = 1; }\n").features_check)
        self.assertFalse(self._sel("platforms/linux/gui/x.rs", "fn f() {}\n").features_check)

    def test_text_checks_go_first_and_build_checks_last_in_commands(self):
        sel = changed_tests.Selection(
            boundary_checks=True, core_check=True, features_check=True, linux_check=True, py=True, audit=True
        )

        self.assertEqual(
            [c[1] for c in changed_tests.commands(sel)],
            ["net-boundary", "boundary", "headers", "audit", "test-py", "core-check", "features-check", "linux-check"],
        )

    def test_core_rs_selects_the_text_checks(self):
        for path in ("core/clock.rs", "core/lib.rs", "core/cli/main.rs", "core/tests/x.rs", "core/examples/x.rs"):
            with self.subTest(path=path):
                self.assertTrue(self._sel(path).boundary_checks)
        for path in ("core/Cargo.toml", "core/web_gui/ui/css/10-shell.css", "platforms/linux/gui/x.rs", "README.md"):
            with self.subTest(path=path):
                self.assertFalse(self._sel(path).boundary_checks)


LIB_RS = """pub mod clock;
#[cfg(feature = "net-hyper")]
pub mod exit;
pub mod node;
#[cfg(all(
    feature = "gui",
    any(target_os = "macos", target_os = "linux")
))]
pub mod tray;
#[cfg(not(feature = "net-hyper"))]
mod stub;
#[cfg(any(test, feature = "gui"))]
mod shared;
"""
NODE_RS = """#[cfg(feature = "net-hyper")]
mod start;
mod output;
#[cfg(test)]
#[path = "output_tests.rs"]
mod tests;
#[cfg(all(test, feature = "net-hyper"))]
mod stack_tests;
"""


class SelectCoreCheck(unittest.TestCase):
    """select() — `core-check` for the files that the build without features compiles."""

    def _core_check(self, path, text=""):
        src = _sources()
        src.texts = {"core/lib.rs": LIB_RS, "core/node/mod.rs": NODE_RS, "core/node.rs": "", path: text}
        if path == "core/lib.rs":
            src.texts[path] = LIB_RS
        return changed_tests.select([path], src).core_check

    def test_module_built_without_features_selects_core_check(self):
        for path in ("core/lib.rs", "core/Cargo.toml", "core/clock.rs", "core/clock_tests.rs", "core/node/output.rs",
                     "core/node/output_tests.rs", "core/stub.rs", "core/shared.rs"):
            with self.subTest(path=path):
                self.assertTrue(self._core_check(path))

    def test_module_behind_a_feature_does_not_select_core_check(self):
        for path in ("core/exit/mod.rs", "core/exit/pool/wait.rs", "core/tray/app.rs", "core/node/start/network.rs",
                     "core/node/stack_tests/path_tests.rs", "core/node/stack_tests.rs"):
            with self.subTest(path=path):
                self.assertFalse(self._core_check(path))

    def test_cfg_feature_in_a_module_behind_a_feature_selects_core_check(self):
        self.assertTrue(self._core_check("core/exit/mod.rs", '#[cfg(feature = "gui")]\nmod x;\n'))

    def test_undeclared_module_selects_core_check(self):
        self.assertTrue(self._core_check("core/node/renamed.rs"))

    def test_files_outside_the_library_do_not_select_core_check(self):
        for path in ("core/cli/main.rs", "core/tests/x.rs", "core/examples/x.rs", "core/web_gui/ui/index.html"):
            with self.subTest(path=path):
                self.assertFalse(self._core_check(path, '#[cfg(feature = "gui")]\nfn f() {}\n'))


class SelectPlatformCrates(unittest.TestCase):
    """select() — platform crates: the host OS runs everything, a foreign OS nothing, build files fall to the catch-all."""

    def test_host_platform_gui_selects_full(self):
        with mock.patch.dict(os.environ, {"CHANGED_TESTS_HOST_OS": "macos"}):
            sel = changed_tests.select(["platforms/macos/gui/backend.rs"], _sources())

        self.assertTrue(sel.full)

    def test_host_platform_manifest_selects_full(self):
        with mock.patch.dict(os.environ, {"CHANGED_TESTS_HOST_OS": "linux"}):
            sel = changed_tests.select(["platforms/linux/Cargo.toml"], _sources())

        self.assertTrue(sel.full)

    def test_foreign_platform_gui_selects_nothing(self):
        with mock.patch.dict(os.environ, {"CHANGED_TESTS_HOST_OS": "macos"}):
            sel = changed_tests.select(["platforms/windows/gui/backend.rs"], _sources())

        self.assertEqual(
            (sel.full, sel.py, sel.js, sel.web_check, sel.android), (False, False, False, False, False)
        )

    def test_platform_build_script_selects_py_only(self):
        with mock.patch.dict(os.environ, {"CHANGED_TESTS_HOST_OS": "macos"}):
            sel = changed_tests.select(["platforms/linux/build/build.sh"], _sources())

        self.assertEqual((sel.full, sel.py, sel.js), (False, True, False))


class TrayEditSelectsPlatformCrate(unittest.TestCase):
    """select() — the platform crates read the tray texts of the core."""

    def test_core_tray_edit_selects_host_platform_crate(self):
        with mock.patch.dict(os.environ, {"CHANGED_TESTS_HOST_OS": "macos"}):
            sel = changed_tests.select(["core/tray/app/tray_texts.rs"], _sources())

        self.assertEqual(sel.platform_crate, "meshtown-macos")
        self.assertIn("tray::app", sel.lib_modules)
        self.assertFalse(sel.full)

    def test_core_tray_edit_on_a_host_without_a_crate_selects_no_platform_crate(self):
        with mock.patch.dict(os.environ, {"CHANGED_TESTS_HOST_OS": ""}):
            sel = changed_tests.select(["core/tray/app/tray_texts.rs"], _sources())

        self.assertEqual(sel.platform_crate, "")

    def test_md_under_linux_platform_does_not_select_linux_check(self):
        sel = changed_tests.select(["platforms/linux/README.md"], _sources())

        self.assertFalse(sel.linux_check)
        self.assertIn("platforms/linux/README.md → no-op (md)", sel.reasons)
