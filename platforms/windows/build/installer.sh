#!/bin/sh
# Builds the Windows installer (NSIS): dist/meshtown-setup-<version>.exe.
# Usage: platforms/windows/build/installer.sh [<gui-exe> <window-exe>]
# <window-exe> is meshtown-window.exe, the native window; it goes next to meshtown.exe. Give both or none.
# Without arguments the files are dist/meshtown-windows-gui-<version>.exe and dist/meshtown-window-windows-<version>.exe
# (platforms/windows/build/build.sh gui).
# A VERSION set in the environment wins over the Cargo.toml one: that is how an older installer is built
# for an upgrade check.
# wintun.dll (pinned Wintun release) is fetched through wintun_fetch (scripts/release/wintun.sh).
# makensis comes from PATH; without it, a container ($CONTAINER, debian + nsis) runs it.
# Environment variables (defaults in scripts/release/lib.sh): DIST, BUILD_ROOT, CONTAINER.
set -e

if [ "$#" -eq 1 ] || [ "$#" -gt 2 ]; then
  echo "usage: installer.sh [<gui-exe> <window-exe>]" >&2
  exit 2
fi

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
WANT_VERSION="${VERSION:-}"
# shellcheck source=../../../scripts/release/lib.sh
. "$SCRIPT_DIR/../../../scripts/release/lib.sh"
# shellcheck source=../../../scripts/release/wintun.sh
. "$SCRIPT_DIR/../../../scripts/release/wintun.sh"
[ -z "$WANT_VERSION" ] || VERSION="$WANT_VERSION"

EXE="${1:-$DIST/meshtown-windows-gui-$VERSION.exe}"
if [ ! -f "$EXE" ]; then
  echo "gui exe not found: $EXE (build it with: platforms/windows/build/build.sh gui)" >&2
  exit 1
fi
EXE="$(cd "$(dirname "$EXE")" && pwd)/$(basename "$EXE")"
WINDOW="${2:-$DIST/meshtown-window-windows-$VERSION.exe}"
if [ ! -f "$WINDOW" ]; then
  echo "window exe not found: $WINDOW (build it with: platforms/windows/build/build.sh gui)" >&2
  exit 1
fi
WINDOW="$(cd "$(dirname "$WINDOW")" && pwd)/$(basename "$WINDOW")"

# wintun.dll goes into the installer next to the exe (the TUN mode loads it from there).
WINTUN_DIR="$BUILD_ROOT/wintun/amd64"
wintun_fetch "$WINTUN_DIR/wintun.dll"
WINTUN_DIR="$(cd "$WINTUN_DIR" && pwd)"

mkdir -p "$DIST"
DIST="$(cd "$DIST" && pwd)"
OUT="$DIST/meshtown-setup-$VERSION.exe"

if command -v makensis >/dev/null 2>&1; then
  makensis -V2 -DVERSION="$VERSION" -DEXE="$EXE" -DWINDOW="$WINDOW" -DWINTUN="$WINTUN_DIR/wintun.dll" -DOUTFILE="$OUT" "$SCRIPT_DIR/installer.nsi"
else
  # Everything the script needs is mounted under /in (read-only) and /out.
  "$CONTAINER" run $CONTAINER_RUN_FLAGS \
    -v "$SCRIPT_DIR:/in/nsi:ro" -v "$(dirname "$EXE"):/in/exe:ro" -v "$(dirname "$WINDOW"):/in/window:ro" -v "$WINTUN_DIR:/in/wintun:ro" -v "$DIST:/out" \
    debian:stable-slim \
    sh -c "export DEBIAN_FRONTEND=noninteractive && apt-get update -qq && apt-get install -y -qq nsis >/dev/null && cd /in/nsi && makensis -V2 -DVERSION='$VERSION' -DEXE='/in/exe/$(basename "$EXE")' -DWINDOW='/in/window/$(basename "$WINDOW")' -DWINTUN='/in/wintun/wintun.dll' -DOUTFILE='/out/meshtown-setup-$VERSION.exe' installer.nsi"
fi
echo "installer: $OUT"
build_keep_two "$DIST" meshtown-setup .exe
