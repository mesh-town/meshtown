"""Tests of the maintainer scripts: the file 10-open-folders.conf, which opens the folders of the service.

Run from the tree root: python3 -m unittest discover -s platforms/linux/build/debian -t platforms/linux/build/debian
"""

import shutil
import unittest

from script_sandbox import Sandbox

# An owner's drop-in with a command of their own; the argument is the settings file.
OWN_COMMAND = "[Service]\nExecStart=\nExecStart=/usr/bin/meshtown run --config {}\n"

# The lines that turn off everything that needs a folder view.
OPEN_LINES = ("ProtectSystem=no", "ReadWritePaths=", "ProtectHome=no", "PrivateTmp=no", "PrivateDevices=no",
              "ProtectKernelTunables=no", "ProtectKernelModules=no", "ProtectKernelLogs=no", "ProtectControlGroups=no",
              "InaccessiblePaths=", "TemporaryFileSystem=", "BindReadOnlyPaths=")


@unittest.skipUnless(shutil.which("sh"), "sh is not installed")
class OpenFolders(unittest.TestCase):
    def test_own_settings_folder_opens_folders_before_reload(self):
        # given
        box = Sandbox(self, systemd=True)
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
                box = Sandbox(self, systemd=True)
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
                box = Sandbox(self, systemd=True)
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
                box = Sandbox(self, systemd=True)
                box.drop_in("override.conf", f"[Service]\nExecStart=\nExecStart={folder}/mt run --config /etc/meshtown/config.json\n")
                # when
                box.run("postinst", "configure", "0.3.1")
                # then
                self.assertIsNotNone(box.open_folders())

    def test_a_broken_link_does_not_hide_the_own_folder(self):
        # given: grep reports an error for the link
        box = Sandbox(self, systemd=True)
        own = box.drop_in("override.conf", OWN_COMMAND.format("/srv/meshtown/config.json"))
        (own.parent / "old.conf").symlink_to(own.parent / "missing")
        # when
        box.run("postinst", "configure", "0.3.1")
        # then
        self.assertIsNotNone(box.open_folders())

    def test_own_folder_in_a_container_opens_everything(self):
        # given
        box = Sandbox(self, systemd=True, refused_run="*")
        box.drop_in("override.conf", OWN_COMMAND.format("/srv/meshtown/config.json"))
        # when
        box.run("postinst", "configure", "0.3.1")
        # then
        lines = box.open_folders().splitlines()
        self.assertIn("TemporaryFileSystem=", lines)
        self.assertIn("ProtectControlGroups=no", lines)

    def test_open_folders_file_goes_away_with_its_reason(self):
        # given
        box = Sandbox(self, systemd=True)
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
                box = Sandbox(self, systemd=True, refused_run=refused)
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
                box = Sandbox(self, systemd=True, refused_run="*", run_status=status)
                # when
                result = box.run("postinst", "configure", "0.3.1")
                # then
                self.assertEqual(result.code, 0, result.err)
                self.assertIsNone(box.open_folders())
                self.assertEqual(box.verbs(), ["daemon-reload", "try-restart"])

    def test_remove_deletes_only_its_own_drop_in(self):
        for action in ("remove", "purge"):
            for systemd in (True, False):
                with self.subTest(action=action, systemd=systemd):
                    # given
                    box = Sandbox(self, systemd=systemd)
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
