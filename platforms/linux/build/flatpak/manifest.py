#!/usr/bin/env python3
"""Print the Flatpak manifest (JSON) of Mesh Town. Standard library only.

  manifest.py --version <X.Y.Z> --date <YYYY-MM-DD> [--notes <file>] --local <repository root>   build from a local tree
  manifest.py --version <X.Y.Z> --date <YYYY-MM-DD> [--notes <file>] --git <tag> <commit>        build from a git tag (Flathub)

The build writes the version and the date into the <release> line of the metainfo file.
The build also points the screenshot links of the metainfo file at the tag v<version> instead of main.
With --notes, the build also puts the content of the file (a <description> element) inside the <release> element.

Both variants read cargo-sources.json from the folder of the manifest (see cargo-sources.sh).
"""

import json
import re
import shlex
import sys

APP_ID = "io.github.mesh_town.MeshTown"
REPO_URL = "https://github.com/mesh-town/meshtown"
BINARY = "meshtown"
WINDOW_BINARY = "meshtown-window"
GNOME_VERSION = "51"

FINISH_ARGS = [
    "--share=network",
    "--share=ipc",
    "--socket=wayland",
    "--socket=fallback-x11",
    # The window (WebKitGTK) renders with the GPU.
    "--device=dri",
    "--talk-name=org.kde.StatusNotifierWatcher",
    # Notifications go through the Notification portal, so they need no bus permission.
    # The tray library (ksni) owns the name org.kde.StatusNotifierItem-<pid>-<n>.
    # tray-icon (up to 0.28) has no option to stop this.
    # In the sandbox the app has PID 2, and the first tray has number 1.
    "--own-name=org.kde.StatusNotifierItem-2-1",
]

WL_CLIPBOARD = {
    "name": "wl-clipboard",
    "buildsystem": "meson",
    "config-opts": ["-Dzshcompletiondir=no", "-Dfishcompletiondir=no"],
    "sources": [
        {
            "type": "archive",
            "url": "https://github.com/bugaevc/wl-clipboard/archive/refs/tags/v2.3.0.tar.gz",
            "sha256": "b4dc560973f0cd74e02f817ffa2fd44ba645a4f1ea94b7b9614dacc9f895f402",
        }
    ],
}

METAINFO = f"platforms/linux/build/flatpak/{APP_ID}.metainfo.xml"
USAGE = "usage: manifest.py --version <X.Y.Z> --date <YYYY-MM-DD> [--notes <file>] (--local <root> | --git <tag> <commit>)"


def release_command(version, date):
    """The sed command that sets the only <release> line of the metainfo file."""
    line = f'<release version="{version}" date="{date}"/>'
    return f"sed -i 's|<release version=\"[^\"]*\" date=\"[^\"]*\"/>|{line}|' {METAINFO}"


def screenshots_command(version):
    """The sed command that moves the screenshot links of the metainfo file from main to the tag of the version."""
    old = "/meshtown/main/docs/screenshots/"
    new = f"/meshtown/v{version}/docs/screenshots/"
    return f"sed -i 's|{old}|{new}|g' {METAINFO}"


def release_command_with_notes(version, date, notes):
    """The sed command that sets the only <release> line and puts the notes inside it."""
    text = " ".join(notes.split())
    for char in ("\\", "&", "|"):
        text = text.replace(char, "\\" + char)
    line = f'<release version="{version}" date="{date}">{text}</release>'
    script = f's|<release version="[^"]*" date="[^"]*"/>|{line}|'
    return f"sed -i {shlex.quote(script)} {METAINFO}"


def build_commands(version, date, notes=None):
    return [
        # core/Cargo.toml adds "dylib" for the tests; the release builds remove it, as the release scripts do.
        'sed -i "/^crate-type *=/d" core/Cargo.toml',
        release_command_with_notes(version, date, notes) if notes else release_command(version, date),
        screenshots_command(version),
        *BUILD_COMMANDS,
    ]


BUILD_COMMANDS = [
    "cargo --offline build --release -p meshtown-linux -p meshtown-window",
    f"install -Dm755 target/release/meshtown-linux /app/bin/{BINARY}",
    f"install -Dm755 target/release/{WINDOW_BINARY} /app/bin/{WINDOW_BINARY}",
    f"install -Dm644 platforms/linux/build/flatpak/{APP_ID}.desktop /app/share/applications/{APP_ID}.desktop",
    f"install -Dm644 {METAINFO} /app/share/metainfo/{APP_ID}.metainfo.xml",
    f"install -Dm644 platforms/linux/build/flatpak/{APP_ID}.svg /app/share/icons/hicolor/scalable/apps/{APP_ID}.svg",
]


def split_flags(args):
    """Return (version, date, remaining args); raise ValueError when a flag is missing or malformed."""
    values, rest, i = {}, [], 0
    while i < len(args):
        if args[i] in ("--version", "--date") and i + 1 < len(args):
            values[args[i]] = args[i + 1]
            i += 2
        else:
            rest.append(args[i])
            i += 1
    version, date = values.get("--version"), values.get("--date")
    if not version or not date or not re.fullmatch(r"\d+\.\d+\.\d+", version) or not re.fullmatch(r"\d{4}-\d{2}-\d{2}", date):
        raise ValueError(USAGE)
    return version, date, rest


def read_notes(args):
    """Return (notes text or None, remaining args); raise ValueError when --notes has no readable file."""
    if "--notes" not in args:
        return None, args
    i = args.index("--notes")
    if i + 1 >= len(args):
        raise ValueError(USAGE)
    try:
        with open(args[i + 1], encoding="utf-8") as handle:
            notes = handle.read()
    except OSError as error:
        raise ValueError(f"cannot read notes: {error}") from error
    return notes, args[:i] + args[i + 2:]


def app_source(args):
    """The source of the app module: a local directory or a pinned git tag."""
    if not args:
        raise ValueError(USAGE)
    if args[0] == "--local" and len(args) == 2:
        return {"type": "dir", "path": args[1]}
    if args[0] == "--git" and len(args) == 3:
        return {"type": "git", "url": REPO_URL, "tag": args[1], "commit": args[2]}
    raise ValueError(USAGE)


def app_module(source, version, date, notes=None):
    return {
        "name": "meshtown",
        "buildsystem": "simple",
        "build-options": {
            "append-path": "/usr/lib/sdk/rust-stable/bin",
            "env": {"CARGO_HOME": "/run/build/meshtown/cargo"},
        },
        "build-commands": build_commands(version, date, notes),
        "sources": [source, "cargo-sources.json"],
    }


def build_manifest(args):
    version, date, rest = split_flags(args)
    notes, rest = read_notes(rest)
    return {
        "id": APP_ID,
        # The window needs webkit2gtk-4.1, which the freedesktop runtime lacks.
        "runtime": "org.gnome.Platform",
        "runtime-version": GNOME_VERSION,
        "sdk": "org.gnome.Sdk",
        "sdk-extensions": ["org.freedesktop.Sdk.Extension.rust-stable"],
        "command": BINARY,
        "finish-args": list(FINISH_ARGS),
        "modules": [WL_CLIPBOARD, app_module(app_source(rest), version, date, notes)],
    }


def main(argv):
    try:
        manifest = build_manifest(argv)
    except (ValueError, IndexError) as error:
        print(error, file=sys.stderr)
        return 2
    print(json.dumps(manifest, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
