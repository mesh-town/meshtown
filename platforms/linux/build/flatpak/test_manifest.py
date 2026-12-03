"""Tests of manifest.py and the files next to it.

Run from the tree root: python3 -m unittest discover -s platforms/linux/build/flatpak -t platforms/linux/build/flatpak
"""

import re
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

import manifest

HERE = Path(__file__).resolve().parent
APP_ID = "io.github.mesh_town.MeshTown"
ALLOWED_AT = ("noreply",)


def app_module(args):
    return manifest.build_manifest(args)["modules"][-1]


class ManifestTests(unittest.TestCase):
    def test_local_source_is_dir(self):
        source = app_module(["--local", "/some/root"])["sources"][0]
        self.assertEqual(source, {"type": "dir", "path": "/some/root"})

    def test_git_source_pins_commit(self):
        source = app_module(["--git", "v1.2.3", "abc123"])["sources"][0]
        self.assertEqual(source["type"], "git")
        self.assertEqual(source["tag"], "v1.2.3")
        self.assertEqual(source["commit"], "abc123")

    def test_branch_is_stable(self):
        self.assertEqual(manifest.build_manifest(["--local", "/r"])["branch"], "stable")

    def test_command_and_binary_name(self):
        built = manifest.build_manifest(["--local", "/r"])
        self.assertEqual(built["command"], "meshtown")
        commands = app_module(["--local", "/r"])["build-commands"]
        self.assertTrue(any(c.endswith(" /app/bin/meshtown") for c in commands))
        self.assertIn("cargo-sources.json", app_module(["--local", "/r"])["sources"])

    def test_build_removes_dylib_crate_type(self):
        commands = app_module(["--local", "/r"])["build-commands"]
        self.assertIn("crate-type", commands[0])
        self.assertTrue(commands[1].startswith("cargo --offline build"))

    def test_finish_args(self):
        args = manifest.build_manifest(["--local", "/r"])["finish-args"]
        self.assertEqual(args[:6], [
            "--share=network", "--share=ipc", "--socket=wayland", "--socket=fallback-x11",
            "--talk-name=org.kde.StatusNotifierWatcher", "--talk-name=org.freedesktop.Notifications",
        ])
        # Flathub refuses the wildcard org.kde.*: the name is exact.
        self.assertEqual(args[6:], ["--own-name=org.kde.StatusNotifierItem-2-1"])
        for bad in ("--filesystem=*", "--socket=session-bus", "--device=all"):
            self.assertNotIn(bad, args)

    def test_metainfo_ids_match(self):
        root = ET.parse(HERE / f"{APP_ID}.metainfo.xml").getroot()
        self.assertEqual(root.findtext("id"), manifest.APP_ID)
        self.assertEqual(root.findtext("launchable"), f"{APP_ID}.desktop")
        self.assertTrue((HERE / f"{APP_ID}.desktop").is_file())
        self.assertEqual(root.findtext("project_license"), "AGPL-3.0-only")

    def test_no_personal_data(self):
        for path in HERE.iterdir():
            if path.suffix in (".svg", ".pyc") or path.name in (Path(__file__).name, "cargo-sources.json", "local.json") or not path.is_file():
                continue
            text = path.read_text(encoding="utf-8")
            self.assertIsNone(re.search(r"[\u0400-\u04ff]", text), path.name)
            for word in re.findall(r"\S*@\S*", text):
                self.assertTrue(any(ok in word for ok in ALLOWED_AT), f"{path.name}: {word}")


if __name__ == "__main__":
    unittest.main()
