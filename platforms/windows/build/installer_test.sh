#!/bin/sh
# Checks the argument rules of installer.sh. Needs no makensis and no network.
# Usage: platforms/windows/build/installer_test.sh
set -u
DIR="$(cd "$(dirname "$0")" && pwd)"
fail=0

out="$(sh "$DIR/installer.sh" some-gui.exe 2>&1)"
code=$?
if [ "$code" -eq 0 ] || ! printf '%s' "$out" | grep -q '^usage:'; then
  echo "FAIL: one argument must give a usage line and a non-zero code (code $code): $out" >&2
  fail=1
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
: > "$tmp/gui.exe"
out="$(sh "$DIR/installer.sh" "$tmp/gui.exe" "$tmp/missing.exe" 2>&1)"
code=$?
if [ "$code" -eq 0 ] || ! printf '%s' "$out" | grep -q 'window exe not found'; then
  echo "FAIL: a missing window exe must be an error (code $code): $out" >&2
  fail=1
fi

[ "$fail" -eq 0 ] && echo "installer_test: ok"
exit "$fail"
