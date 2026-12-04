#!/usr/bin/env bash
# add_window.sh <archive> <window-archive> <out-archive>
# Writes <out-archive>: the files of <archive> (a release archive with the meshtown program) plus the
# meshtown-window program of <window-archive>, in the same folder as meshtown.
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "usage: add_window.sh <archive> <window-archive> <out-archive>" >&2
  exit 2
fi
archive="$1" window_archive="$2" out="$3"
for f in "$archive" "$window_archive"; do
  if [ ! -f "$f" ]; then
    echo "add_window.sh: missing $f" >&2
    exit 1
  fi
done

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/main" "$tmp/window"
tar xzf "$archive" -C "$tmp/main"
tar xzf "$window_archive" -C "$tmp/window"
binary="$(find "$tmp/main" -type f -name meshtown | head -n 1)"
window="$(find "$tmp/window" -type f -name meshtown-window | head -n 1)"
if [ -z "$binary" ]; then
  echo "add_window.sh: no meshtown binary in $archive" >&2
  exit 1
fi
if [ -z "$window" ]; then
  echo "add_window.sh: no meshtown-window binary in $window_archive" >&2
  exit 1
fi
cp "$window" "$(dirname "$binary")/meshtown-window"
chmod 755 "$(dirname "$binary")/meshtown-window"
mkdir -p "$(dirname "$out")"
out_abs="$(cd "$(dirname "$out")" && pwd)/$(basename "$out")"
tar czf "$out_abs" -C "$tmp/main" .
