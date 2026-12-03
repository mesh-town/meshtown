#!/bin/sh
# Write cargo-sources.json next to this script, from the Cargo.lock of the repository root.
# Usage: cargo-sources.sh [repository root]   (default: the root, four levels above this folder)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=${1:-$(cd "$here/../../../.." && pwd)}
pin=9d86d336a39b9af38b86f114b6ce5820fe260f91
work=${FLATPAK_TMP:-${TMPDIR:-/tmp}/meshtown-flatpak-tools}
mkdir -p "$work/tool"
if [ ! -f "$work/tool/flatpak-cargo-generator.py" ]; then
  curl -fsSL -o "$work/tool/flatpak-cargo-generator.py" \
    "https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/$pin/cargo/flatpak-cargo-generator.py"
fi
if [ ! -x "$work/venv/bin/python3" ]; then
  python3 -m venv "$work/venv"
  "$work/venv/bin/pip" install --quiet aiohttp tomlkit
fi
"$work/venv/bin/python3" -I "$work/tool/flatpak-cargo-generator.py" "$root/Cargo.lock" -o "$here/cargo-sources.json"
