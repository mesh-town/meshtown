#!/bin/sh
# Test of app.sh with fake binaries: WINDOW_BIN puts an executable meshtown-window next to meshtown;
# without WINDOW_BIN the bundle has no window binary. Runs on a Mac only.
# Usage: platforms/macos/build/test_app.sh
set -e

[ "$(uname -s)" = Darwin ] || { echo "skip: not a Mac"; exit 0; }
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

printf '#!/bin/sh\nexit 0\n' > "$WORK/meshtown"
printf '#!/bin/sh\nexit 0\n' > "$WORK/meshtown-window"
chmod +x "$WORK/meshtown" "$WORK/meshtown-window"

fail() { echo "FAIL: $1" >&2; exit 1; }

"$SCRIPT_DIR/app.sh" "$WORK/meshtown" "$WORK/plain" t > /dev/null
MACOS="$WORK/plain/MeshTown.app/Contents/MacOS"
[ -x "$MACOS/meshtown" ] || fail "no meshtown without WINDOW_BIN"
[ ! -e "$MACOS/meshtown-window" ] || fail "meshtown-window without WINDOW_BIN"

WINDOW_BIN="$WORK/meshtown-window" "$SCRIPT_DIR/app.sh" "$WORK/meshtown" "$WORK/full" t > /dev/null
MACOS="$WORK/full/MeshTown.app/Contents/MacOS"
[ -x "$MACOS/meshtown" ] || fail "no meshtown with WINDOW_BIN"
[ -x "$MACOS/meshtown-window" ] || fail "no executable meshtown-window with WINDOW_BIN"
codesign --verify --deep "$WORK/full/MeshTown.app" || fail "signature"
unzip -Z1 "$WORK/full/MeshTown-macos-t.zip" | grep -Fxq "MeshTown.app/Contents/MacOS/meshtown-window" \
  || fail "no meshtown-window in the archive"
plutil -extract NSAppTransportSecurity.NSAllowsLocalNetworking raw "$WORK/full/MeshTown.app/Contents/Info.plist" \
  | grep -qx true || fail "NSAllowsLocalNetworking"

if WINDOW_BIN="$WORK/missing" "$SCRIPT_DIR/app.sh" "$WORK/meshtown" "$WORK/bad" t > /dev/null 2>&1; then
  fail "a missing WINDOW_BIN must stop app.sh"
fi
echo "test_app.sh: ok"
