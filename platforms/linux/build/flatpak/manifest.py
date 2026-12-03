#!/usr/bin/env python3
"""Print the Flatpak manifest (JSON) of Mesh Town. Standard library only.

  manifest.py --local <repository root>      build from a local tree (trial, own repository)
  manifest.py --git <tag> <commit>           build from a git tag (Flathub)

Both variants read cargo-sources.json from the folder of the manifest (see cargo-sources.sh).
"""

import json
import sys

APP_ID = "io.github.mesh_town.MeshTown"
REPO_URL = "https://github.com/mesh-town/meshtown"
BINARY = "meshtown"

FINISH_ARGS = [
    "--share=network",
    "--share=ipc",
    "--socket=wayland",
    "--socket=fallback-x11",
    "--talk-name=org.kde.StatusNotifierWatcher",
    "--talk-name=org.freedesktop.Notifications",
    # The tray library (ksni) owns the name org.kde.StatusNotifierItem-<pid>-<n>.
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

BUILD_COMMANDS = [
    # core/Cargo.toml adds "dylib" for the tests; the release builds remove it, as the release scripts do.
    'sed -i "/^crate-type *=/d" core/Cargo.toml',
    "cargo --offline build --release -p meshtown-linux",
    f"install -Dm755 target/release/meshtown-linux /app/bin/{BINARY}",
    f"install -Dm644 platforms/linux/build/flatpak/{APP_ID}.desktop /app/share/applications/{APP_ID}.desktop",
    f"install -Dm644 platforms/linux/build/flatpak/{APP_ID}.metainfo.xml /app/share/metainfo/{APP_ID}.metainfo.xml",
    f"install -Dm644 platforms/linux/build/flatpak/{APP_ID}.svg /app/share/icons/hicolor/scalable/apps/{APP_ID}.svg",
]


def app_source(args):
    """The source of the app module: a local directory or a pinned git tag."""
    if args[0] == "--local" and len(args) == 2:
        return {"type": "dir", "path": args[1]}
    if args[0] == "--git" and len(args) == 3:
        return {"type": "git", "url": REPO_URL, "tag": args[1], "commit": args[2]}
    raise ValueError("usage: manifest.py --local <root> | --git <tag> <commit>")


def app_module(source):
    return {
        "name": "meshtown",
        "buildsystem": "simple",
        "build-options": {
            "append-path": "/usr/lib/sdk/rust-stable/bin",
            "env": {"CARGO_HOME": "/run/build/meshtown/cargo"},
        },
        "build-commands": BUILD_COMMANDS,
        "sources": [source, "cargo-sources.json"],
    }


def build_manifest(args):
    return {
        "id": APP_ID,
        # flatpak-builder exports to the branch "master" without this field; the repository serves "stable".
        "branch": "stable",
        "runtime": "org.freedesktop.Platform",
        "runtime-version": "26.08",
        "sdk": "org.freedesktop.Sdk",
        "sdk-extensions": ["org.freedesktop.Sdk.Extension.rust-stable"],
        "command": BINARY,
        "finish-args": list(FINISH_ARGS),
        "modules": [WL_CLIPBOARD, app_module(app_source(args))],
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
