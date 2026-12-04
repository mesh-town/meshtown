#!/usr/bin/env bash
# add_window_test.sh: add_window.sh puts meshtown-window next to meshtown and refuses missing input.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() { echo "add_window_test: FAIL: $*" >&2; exit 1; }

mkdir -p "$tmp/a/pkg" "$tmp/w/pkg"
printf '#!/bin/sh\necho node\n' > "$tmp/a/pkg/meshtown"
echo license > "$tmp/a/pkg/LICENSE"
printf '#!/bin/sh\necho window\n' > "$tmp/w/pkg/meshtown-window"
chmod 644 "$tmp/w/pkg/meshtown-window"
tar czf "$tmp/main.tar.gz" -C "$tmp/a" pkg
tar czf "$tmp/window.tar.gz" -C "$tmp/w" pkg

"$here/add_window.sh" "$tmp/main.tar.gz" "$tmp/window.tar.gz" "$tmp/out/result.tar.gz" || fail "build"
mkdir "$tmp/x"
tar xzf "$tmp/out/result.tar.gz" -C "$tmp/x"
[ -f "$tmp/x/pkg/meshtown" ] || fail "meshtown lost"
[ -f "$tmp/x/pkg/LICENSE" ] || fail "LICENSE lost"
[ -x "$tmp/x/pkg/meshtown-window" ] || fail "meshtown-window missing or not executable"
[ "$(sh "$tmp/x/pkg/meshtown-window")" = window ] || fail "wrong window program"

code=0
err="$("$here/add_window.sh" "$tmp/main.tar.gz" "$tmp/none.tar.gz" "$tmp/o2.tar.gz" 2>&1)" || code=$?
[ "$code" != 0 ] || fail "missing window archive accepted"
case "$err" in *missing*) ;; *) fail "no 'missing' in: $err" ;; esac

echo "add_window_test: ok"
