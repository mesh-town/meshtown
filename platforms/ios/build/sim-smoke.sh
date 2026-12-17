#!/usr/bin/env bash
# Runs the app in the iOS simulator and checks the node: the page answers 200 and the SOCKS port answers (a node
# outside a town refuses the route; a node in a town reaches the internet). Starts the app twice to check that the
# node starts again after a stop.
# Usage: sim-smoke.sh [simulator name, default "iPhone 17"]   Exit: 0 pass, 1 fail.
set -uo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
BUILD="${BUILD:-$ROOT/.tmp/build}"
APP="$BUILD/ios/sim/MeshTown.app"
NAME="${1:-iPhone 17}"
BUNDLE=app.meshtown.ios
WEB=17777
SOCKS=11080

fail() { echo "FAIL: $*" >&2; cleanup; exit 1; }

UDID="$(xcrun simctl list devices available | grep -F "    $NAME (" | head -1 | sed -E 's/.*\(([0-9A-F-]{36})\).*/\1/')"
[ -n "$UDID" ] || { echo "FAIL: no simulator named $NAME" >&2; exit 1; }
WAS_BOOTED=0
xcrun simctl list devices | grep -F "$UDID" | grep -q Booted && WAS_BOOTED=1

cleanup() {
  xcrun simctl terminate "$UDID" "$BUNDLE" >/dev/null 2>&1 || true
  [ "$WAS_BOOTED" = 1 ] || xcrun simctl shutdown "$UDID" >/dev/null 2>&1 || true
}

[ -d "$APP" ] || fail "no app at $APP; run build-sim.sh first"
[ "$WAS_BOOTED" = 1 ] || xcrun simctl boot "$UDID" || fail "boot"
xcrun simctl bootstatus "$UDID" -b >/dev/null 2>&1
xcrun simctl install "$UDID" "$APP" || fail "install"

# Prints the HTTP code of the node page, or 000.
page_code() {
  local data tok
  data="$(xcrun simctl get_app_container "$UDID" "$BUNDLE" data 2>/dev/null)" || { echo 000; return; }
  tok="$(tr -d '[:space:]' < "$data/Library/Application Support/meshtown/web-token" 2>/dev/null)"
  [ -n "$tok" ] || { echo 000; return; }
  curl -s -o /dev/null -w '%{http_code}' --max-time 3 -H "X-Meshtown-Token: $tok" "http://127.0.0.1:$WEB/api/state"
}

wait_page() {
  local i
  for i in $(seq 1 60); do
    [ "$(page_code)" = 200 ] && return 0
    sleep 1
  done
  return 1
}

for round in 1 2; do
  # The token of an earlier run stays on disk: the second round proves the node answers again.
  xcrun simctl launch "$UDID" "$BUNDLE" || fail "launch (round $round)"
  wait_page || fail "page did not answer 200 within 60 s (round $round)"
  echo "round $round: page 200"
  if [ "$round" = 1 ]; then
    # Outside a town the node refuses the route (curl exit 97); in a town the site answers 200.
    code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 20 --socks5-hostname "127.0.0.1:$SOCKS" https://example.com)"
    rc=$?
    [ "$code" = 200 ] || [ "$rc" = 97 ] || fail "SOCKS: curl exit $rc, HTTP $code; expected 200 or a SOCKS refusal (97)"
    echo "round 1: SOCKS answers (curl exit $rc, HTTP $code)"
    SHOT="${SHOT:-$BUILD/ios/sim-smoke.png}"
    sleep 20  # the web view loads the page after the first 200; a busy Mac slows it down
    xcrun simctl io "$UDID" screenshot "$SHOT" >/dev/null 2>&1 && echo "screenshot: $SHOT"
  fi
  xcrun simctl terminate "$UDID" "$BUNDLE" >/dev/null 2>&1
  sleep 2
done
cleanup
echo "PASS"
