"""Tests of deb.py: dpkg-deb on a built package and the maintainer scripts.

Run from the tree root: python3 -m unittest discover -s platforms/linux/build/debian -t platforms/linux/build/debian
"""

import os
import shutil
import unittest

from test_support import HAS_DPKG_DEB
from deb_support import FILES, SCRIPT_NAMES, dpkg_deb, sandbox, setup, tmpdir

# An owner's drop-in with a command of their own; the argument is the settings file.
OWN_COMMAND = "[Service]\nExecStart=\nExecStart=/usr/bin/meshtown run --config {}\n"

# The lines that turn off everything that needs a folder view.
OPEN_LINES = ("ProtectSystem=no", "ReadWritePaths=", "ProtectHome=no", "PrivateTmp=no", "PrivateDevices=no",
              "ProtectKernelTunables=no", "ProtectKernelModules=no", "ProtectKernelLogs=no", "ProtectControlGroups=no",
              "InaccessiblePaths=", "TemporaryFileSystem=", "BindReadOnlyPaths=")


@unittest.skipUnless(HAS_DPKG_DEB, "dpkg-deb is not installed")
class RealDpkg(unittest.TestCase):
    def test_info_and_contents_succeed(self):
        # given
        built = setup(self, with_license=True)
        # when
        info = dpkg_deb("--info", built.path)
        contents = dpkg_deb("--contents", built.path)
        # then
        self.assertEqual(info.returncode, 0, info.stderr)
        self.assertEqual(contents.returncode, 0, contents.stderr)
        self.assertIn("Package: meshtown", info.stdout)
        for path in FILES:
            self.assertIn(f"./{path}", contents.stdout)

    def test_reports_the_same_version_and_architecture(self):
        # given
        built = setup(self, arch="arm64", version="2.5.9")
        # when
        version = dpkg_deb("-f", built.path, "Version")
        arch = dpkg_deb("-f", built.path, "Architecture")
        # then
        self.assertEqual((version.returncode, version.stdout.strip()), (0, "2.5.9"))
        self.assertEqual((arch.returncode, arch.stdout.strip()), (0, "arm64"))

    def test_extracts_the_files_with_their_modes(self):
        # given
        built = setup(self, with_license=True)
        target = tmpdir(self) / "root"
        # when
        done = dpkg_deb("--extract", built.path, target)
        # then
        self.assertEqual(done.returncode, 0, done.stderr)
        for path, mode in FILES.items():
            self.assertEqual((target / path).stat().st_mode & 0o777, mode, path)

    def test_control_extracts_with_the_maintainer_scripts(self):
        # given
        built = setup(self)
        target = tmpdir(self) / "DEBIAN"
        # when
        done = dpkg_deb("--control", built.path, target)
        # then
        self.assertEqual(done.returncode, 0, done.stderr)
        for name in SCRIPT_NAMES:
            self.assertTrue(os.access(target / name, os.X_OK), name)


@unittest.skipUnless(shutil.which("sh"), "sh is not installed")
class PostinstScript(unittest.TestCase):
    def test_first_install_reloads_systemd_and_hints_how_to_start(self):
        # given
        box = sandbox(self, systemd=True)
        # when
        result = box.run("postinst", "configure", "")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.verbs(), ["daemon-reload"], "neither enable nor start")
        self.assertIn("systemctl enable --now meshtown", result.out)

    def test_first_install_without_a_previous_version_argument_is_the_same(self):
        # given
        box = sandbox(self, systemd=True)
        # when
        result = box.run("postinst", "configure")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.verbs(), ["daemon-reload"])

    def test_upgrade_reloads_systemd_and_restarts_only_a_running_service(self):
        # given
        box = sandbox(self, systemd=True)
        # when
        result = box.run("postinst", "configure", "0.3.1")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.verbs(), ["daemon-reload", "try-restart"])
        self.assertIn("meshtown", box.journal()[1])

    def test_failing_restart_does_not_fail_the_upgrade(self):
        # given
        box = sandbox(self, systemd=True, fail_verb="try-restart")
        # when
        result = box.run("postinst", "configure", "0.3.1")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.verbs(), ["daemon-reload", "try-restart"])

    def test_hand_made_unit_leaves_systemctl_alone_and_says_so(self):
        # given
        box = sandbox(self, systemd=True, manual_unit=True)
        # when
        upgrade = box.run("postinst", "configure", "0.3.1")
        first = box.run("postinst", "configure", "")
        # then
        self.assertEqual((upgrade.code, first.code), (0, 0))
        self.assertEqual(box.journal(), [])
        self.assertNotEqual(upgrade.out.strip(), "", "a line about the hand-made service")

    def test_no_running_systemd_skips_systemctl_silently(self):
        # given
        box = sandbox(self, systemd=False)
        # when
        upgrade = box.run("postinst", "configure", "0.3.1")
        first = box.run("postinst", "configure", "")
        # then
        self.assertEqual((upgrade.code, first.code), (0, 0), upgrade.err + first.err)
        self.assertEqual(box.journal(), [])

    def test_other_actions_do_nothing(self):
        # given
        box = sandbox(self, systemd=True)
        # when
        result = box.run("postinst", "abort-upgrade", "0.3.1")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.journal(), [])

    def test_own_settings_folder_opens_folders_before_reload(self):
        # given
        box = sandbox(self, systemd=True)
        box.drop_in("override.conf", OWN_COMMAND.format("/srv/meshtown/config.json"))
        # when
        result = box.run("postinst", "configure", "0.3.1")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.reloads_with_open_folders(), 1)
        self.assertEqual(box.verbs(), ["daemon-reload", "try-restart"])
        lines = box.open_folders().splitlines()
        for line in ("ProtectSystem=no", "ProtectHome=no", "PrivateTmp=no", "PrivateDevices=no"):
            self.assertIn(line, lines)
        self.assertFalse([line for line in lines if line.startswith(("InaccessiblePaths", "TemporaryFileSystem"))],
                         "systemd stays closed")
        self.assertIn("without folder restrictions", result.out)

    def test_own_command_with_spaces_or_without_config_opens_folders(self):
        for command in ("ExecStart = /opt/meshtown run --config /srv/mt/config.json\n", "ExecStart=/opt/meshtown run\n"):
            with self.subTest(command=command):
                # given
                box = sandbox(self, systemd=True)
                box.drop_in("override.conf", "[Service]\nExecStart=\n" + command)
                # when
                box.run("postinst", "configure", "0.3.1")
                # then
                self.assertIsNotNone(box.open_folders())

    def test_own_command_with_the_package_folder_changes_nothing(self):
        for command in ("/usr/bin/meshtown run --config /etc/meshtown/config.json", "/opt/mt run --config=/etc/meshtown/my.json",
                        "/srv/root/mt run --config /etc/meshtown/config.json"):
            with self.subTest(command=command):
                # given
                box = sandbox(self, systemd=True)
                box.drop_in("override.conf", f"[Service]\nExecStart=\nExecStart={command}\n")
                # when
                result = box.run("postinst", "configure", "0.3.1")
                # then
                self.assertEqual(result.code, 0, result.err)
                self.assertIsNone(box.open_folders())

    def test_own_program_in_a_home_folder_opens_folders(self):
        for folder in ("/root", "-/root", "/home", "/run/user/1000"):
            with self.subTest(folder=folder):
                # given
                box = sandbox(self, systemd=True)
                box.drop_in("override.conf", f"[Service]\nExecStart=\nExecStart={folder}/mt run --config /etc/meshtown/config.json\n")
                # when
                box.run("postinst", "configure", "0.3.1")
                # then
                self.assertIsNotNone(box.open_folders())

    def test_a_broken_link_does_not_hide_the_own_folder(self):
        # given: grep reports an error for the link
        box = sandbox(self, systemd=True)
        own = box.drop_in("override.conf", OWN_COMMAND.format("/srv/meshtown/config.json"))
        (own.parent / "old.conf").symlink_to(own.parent / "missing")
        # when
        box.run("postinst", "configure", "0.3.1")
        # then
        self.assertIsNotNone(box.open_folders())

    def test_own_folder_in_a_container_opens_everything(self):
        # given
        box = sandbox(self, systemd=True, refused_run="*")
        box.drop_in("override.conf", OWN_COMMAND.format("/srv/meshtown/config.json"))
        # when
        box.run("postinst", "configure", "0.3.1")
        # then
        lines = box.open_folders().splitlines()
        self.assertIn("TemporaryFileSystem=", lines)
        self.assertIn("ProtectControlGroups=no", lines)

    def test_open_folders_file_goes_away_with_its_reason(self):
        # given
        box = sandbox(self, systemd=True)
        box.drop_in("10-open-folders.conf", "[Service]\nProtectSystem=no\n")
        own = box.drop_in("override.conf", "[Service]\nLimitNOFILE=8192\n")
        # when
        result = box.run("postinst", "configure", "0.3.1")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertIsNone(box.open_folders())
        self.assertEqual(box.reloads_with_open_folders(), 0)
        self.assertEqual(own.read_text(), "[Service]\nLimitNOFILE=8192\n")

    def test_upgrade_without_mount_namespaces_opens_folders(self):
        # some images turn off the folder lines themselves, and only TemporaryFileSystem fails there
        for refused in ("*ProtectSystem*", "*TemporaryFileSystem*"):
            with self.subTest(refused=refused):
                # given
                box = sandbox(self, systemd=True, refused_run=refused)
                # when
                result = box.run("postinst", "configure", "0.3.1")
                # then
                self.assertEqual(result.code, 0, result.err)
                self.assertEqual(box.reloads_with_open_folders(), 1)
                self.assertEqual(tuple(line for line in box.open_folders().splitlines() if "=" in line), OPEN_LINES)
                self.assertIn("does not let systemd restrict folders", result.out)

    def test_no_drop_in_when_systemd_run_does_not_work(self):
        # a failure of another kind than 226 is not a reason: no connection, the time limit, an unknown property
        for status in ("", 0, 1, 124):
            with self.subTest(status=status):
                # given
                box = sandbox(self, systemd=True, refused_run="*", run_status=status)
                # when
                result = box.run("postinst", "configure", "0.3.1")
                # then
                self.assertEqual(result.code, 0, result.err)
                self.assertIsNone(box.open_folders())
                self.assertEqual(box.verbs(), ["daemon-reload", "try-restart"])


@unittest.skipUnless(shutil.which("sh"), "sh is not installed")
class PrermScript(unittest.TestCase):
    def test_remove_stops_and_disables_the_service(self):
        # given
        box = sandbox(self, systemd=True)
        # when
        result = box.run("prerm", "remove")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.verbs(), ["stop", "disable"])
        self.assertTrue(all("meshtown" in line for line in box.journal()), box.journal())

    def test_prerm_uninstalls_tunnel_service(self):
        # given: the tunnel unit exists and the program fails (the removal goes on)
        box = sandbox(self, systemd=True, tunnel_unit=True)
        # when
        result = box.run("prerm", "remove")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.meshtown_calls(), ["tunnel-service uninstall"])

    def test_failing_tunnel_uninstall_prints_the_command(self):
        # given
        box = sandbox(self, systemd=True, tunnel_unit=True)
        # when
        result = box.run("prerm", "remove")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertIn("sudo /usr/local/libexec/meshtown-tunnel tunnel-service uninstall", result.err)
        self.assertEqual(box.verbs(), ["stop", "disable"])

    def test_a_removed_tunnel_service_is_not_mentioned(self):
        # given
        box = sandbox(self, systemd=True, tunnel_unit=True, tunnel_fails=False)
        # when
        result = box.run("prerm", "remove")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.meshtown_calls(), ["tunnel-service uninstall"])
        self.assertEqual(result.err, "")

    def test_prerm_without_tunnel_unit_does_not_call_the_program(self):
        # given
        box = sandbox(self, systemd=True)
        # when
        result = box.run("prerm", "remove")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.meshtown_calls(), [])

    def test_upgrade_does_nothing(self):
        # given
        box = sandbox(self, systemd=True, tunnel_unit=True)
        # when
        result = box.run("prerm", "upgrade", "0.3.2")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.journal(), [])
        self.assertEqual(box.meshtown_calls(), [])
        self.assertEqual(result.err, "")

    def test_failing_stop_does_not_stop_the_removal(self):
        # given
        box = sandbox(self, systemd=True, fail_verb="stop")
        # when
        result = box.run("prerm", "remove")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.verbs(), ["stop", "disable"])


@unittest.skipUnless(shutil.which("sh"), "sh is not installed")
class PostrmScript(unittest.TestCase):
    def test_remove_reloads_systemd(self):
        # given
        box = sandbox(self, systemd=True)
        # when
        result = box.run("postrm", "remove")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.verbs(), ["daemon-reload"])

    def test_purge_reloads_systemd_and_keeps_the_node_state(self):
        # given
        box = sandbox(self, systemd=True)
        state = box.root / "etc" / "meshtown"
        state.mkdir(parents=True)
        (state / "config.json").write_text('{"network": "kept"}\n')
        (state / "node.key").write_bytes(b"\x01\x02\x03")
        # when
        result = box.run("postrm", "purge")
        # then
        self.assertEqual(result.code, 0, result.err)
        self.assertEqual(box.verbs(), ["daemon-reload"])
        self.assertEqual((state / "config.json").read_text(), '{"network": "kept"}\n')
        self.assertEqual((state / "node.key").read_bytes(), b"\x01\x02\x03")
        self.assertEqual(sorted(p.name for p in state.iterdir()), ["config.json", "node.key"])

    def test_remove_deletes_only_its_own_drop_in(self):
        for action in ("remove", "purge"):
            for systemd in (True, False):
                with self.subTest(action=action, systemd=systemd):
                    # given
                    box = sandbox(self, systemd=systemd)
                    box.drop_in("10-open-folders.conf", "[Service]\nProtectSystem=no\n")
                    own = box.drop_in("override.conf", "[Service]\nLimitNOFILE=8192\n")
                    # when
                    result = box.run("postrm", action)
                    # then
                    self.assertEqual(result.code, 0, result.err)
                    self.assertIsNone(box.open_folders())
                    self.assertTrue(own.exists())


if __name__ == "__main__":
    unittest.main()
