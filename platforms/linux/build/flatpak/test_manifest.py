"""Tests of manifest.py and the files next to it.

Run from the tree root: python3 -m unittest discover -s platforms/linux/build/flatpak -t platforms/linux/build/flatpak
"""

import contextlib
import io
import re
import shlex
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

import manifest

HERE = Path(__file__).resolve().parent
APP_ID = "io.github.mesh_town.MeshTown"
# Shell words with "@" ("$@", "${a[@]}") are not mail addresses.
ALLOWED_AT = ("noreply", "\"$@\"", "[@]")
V = ["--version", "0.9.1", "--date", "2027-01-02"]
METAINFO = HERE / f"{APP_ID}.metainfo.xml"
ROOT = HERE.parents[3]


def app_module(args):
    return manifest.build_manifest(args)["modules"][-1]


class ManifestTests(unittest.TestCase):
    def test_local_source_is_dir(self):
        source = app_module(V + ["--local", "/some/root"])["sources"][0]
        self.assertEqual(source, {"type": "dir", "path": "/some/root"})

    def test_git_source_pins_commit(self):
        source = app_module(V + ["--git", "v1.2.3", "abc123"])["sources"][0]
        self.assertEqual(source["type"], "git")
        self.assertEqual(source["tag"], "v1.2.3")
        self.assertEqual(source["commit"], "abc123")

    def test_no_toplevel_branch(self):
        # The Flathub linter refuses a toplevel "branch"; the dist build gives --default-branch=stable.
        for source in (["--local", "/r"], ["--git", "v1.2.3", "abc123"]):
            self.assertNotIn("branch", manifest.build_manifest(V + source))

    def test_command_and_binary_name(self):
        built = manifest.build_manifest(V + ["--local", "/r"])
        self.assertEqual(built["command"], "meshtown")
        commands = app_module(V + ["--local", "/r"])["build-commands"]
        self.assertTrue(any(c.endswith(" /app/bin/meshtown") for c in commands))
        self.assertIn("cargo-sources.json", app_module(V + ["--local", "/r"])["sources"])

    def test_build_removes_dylib_crate_type(self):
        commands = app_module(V + ["--local", "/r"])["build-commands"]
        self.assertIn("crate-type", commands[0])
        self.assertTrue(any(c.startswith("cargo --offline build") for c in commands))

    def test_release_line_rewritten(self):
        command = app_module(V + ["--local", "/r"])["build-commands"][1]
        self.assertTrue(command.startswith("sed "))
        self.assertIn(f"{APP_ID}.metainfo.xml", command)
        self.assertIn("0.9.1", command)
        self.assertIn("2027-01-02", command)

    def test_release_sed_matches_metainfo(self):
        command = app_module(V + ["--local", "/r"])["build-commands"][1]
        match = re.search(r"sed -i 's\|(.*?)\|(.*)\|' ", command)
        pattern = match.group(1).replace('\\"', '"')
        text = METAINFO.read_text(encoding="utf-8")
        result, count = re.subn(pattern, match.group(2).replace('\\"', '"'), text)
        self.assertEqual(count, 1)
        self.assertIn('<release version="0.9.1" date="2027-01-02"/>', result)

    def test_missing_version_refuses(self):
        for args in (["--local", "/r"], ["--date", "2027-01-02", "--local", "/r"], ["--version", "0.9.1", "--local", "/r"]):
            with contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(manifest.main(args), 2)

    def test_summary_short(self):
        root = ET.parse(METAINFO).getroot()
        self.assertLessEqual(len(root.findtext("summary")), 35)

    def test_screenshots(self):
        root = ET.parse(METAINFO).getroot()
        shots = root.findall("./screenshots/screenshot")
        self.assertGreaterEqual(len([s for s in shots if s.get("type") == "default"]), 1)
        prefix = "https://raw.githubusercontent.com/mesh-town/meshtown/"
        for image in root.iter("image"):
            self.assertTrue(image.text.startswith(prefix), image.text)
            self.assertTrue((ROOT / "docs/screenshots/linux" / image.text.rsplit("/", 1)[1]).is_file(), image.text)

    def test_screenshots_point_to_tag(self):
        command = next(c for c in app_module(["--version", "1.2.3", "--date", "2027-01-02", "--local", "/r"])["build-commands"]
                       if "docs/screenshots" in c)
        match = re.search(r"sed -i 's\|(.*?)\|(.*)\|g' ", command)
        text = METAINFO.read_text(encoding="utf-8")
        result = re.sub(match.group(1), match.group(2), text)
        images = [image.text for image in ET.fromstring(text).iter("image")]
        self.assertGreaterEqual(len(images), 1)
        for image in images:
            self.assertIn("/meshtown/main/docs/screenshots/", image)
            self.assertIn(image.replace("/main/", "/v1.2.3/"), result)
        self.assertNotIn("/meshtown/main/", result)
        # Without --version the build refuses, so no command exists that could keep or change the links.
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(manifest.main(["--local", "/r"]), 2)

    def test_finish_args(self):
        args = manifest.build_manifest(V + ["--local", "/r"])["finish-args"]
        self.assertEqual(args[:4], ["--share=network", "--share=ipc", "--socket=wayland", "--socket=fallback-x11"])
        self.assertEqual(args[5:6], ["--talk-name=org.kde.StatusNotifierWatcher"])
        # The tray skips its bus name in the sandbox, so no --own-name is needed.
        self.assertEqual(len(args), 6)
        self.assertFalse([a for a in args if a.startswith("--own-name")])
        for bad in ("--filesystem=*", "--socket=session-bus", "--device=all"):
            self.assertNotIn(bad, args)

    def test_finish_args_minimal(self):
        args = manifest.build_manifest(V + ["--local", "/r"])["finish-args"]
        # Notifications use the portal. the vendored tray-icon skips the tray bus name in the sandbox.
        self.assertFalse([a for a in args if "org.freedesktop.Notifications" in a])

    def test_runtime_is_gnome(self):
        built = manifest.build_manifest(V + ["--local", "/r"])
        self.assertEqual(built["runtime"], "org.gnome.Platform")
        self.assertEqual(built["sdk"], "org.gnome.Sdk")
        self.assertIn("org.freedesktop.Sdk.Extension.rust-stable", built["sdk-extensions"])

    def test_metainfo_describes_proxy(self):
        text = METAINFO.read_text()
        self.assertIn("SOCKS", text)
        self.assertIn("no VPN mode", text)

    def test_finish_args_has_dri(self):
        self.assertIn("--device=dri", manifest.build_manifest(V + ["--local", "/r"])["finish-args"])

    def test_installs_window_binary(self):
        commands = app_module(V + ["--local", "/r"])["build-commands"]
        self.assertIn("-p meshtown-window", " ".join(commands))
        self.assertTrue(any(c.endswith(" /app/bin/meshtown-window") for c in commands))

    def test_notes_go_into_release(self):
        notes = "<description>\n<ul><li>Fish &amp; chips | more</li></ul>\n</description>\n"
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "notes.xml"
            path.write_text(notes, encoding="utf-8")
            command = app_module(V + ["--notes", str(path), "--local", "/r"])["build-commands"][1]
        script = shlex.split(command)[2]
        self.assertIn('<release version="0.9.1" date="2027-01-02"><description>', script)
        self.assertIn("Fish \\&amp; chips \\| more", script)
        self.assertTrue(script.endswith("</description></release>|"))
        self.assertTrue(command.endswith(METAINFO.name))

    def test_no_notes_keeps_release_line(self):
        command = app_module(V + ["--local", "/r"])["build-commands"][1]
        self.assertIn('"/>|<release version="0.9.1" date="2027-01-02"/>|', command)
        self.assertNotIn("</release>", command)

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
