#!/usr/bin/env bash
# on-version.sh <X.Y.Z> <YYYY-MM-DD>: sets the version and the date in the <release …/> line of the Flatpak metainfo
# file and prints the path of the file, relative to the repository root, on one line.
# Run it from the repository root. A wrong argument or a missing <release …/> line gives exit code 2; the file stays as is.
set -euo pipefail

file="platforms/linux/build/flatpak/io.github.mesh_town.MeshTown.metainfo.xml"
pattern='<release version="[^"]*" date="[^"]*"/>'

usage() {
  echo "usage: on-version.sh <X.Y.Z> <YYYY-MM-DD>" >&2
  exit 2
}

if [ "$#" -ne 2 ]; then
  usage
fi
version="$1"
date="$2"
printf '%s\n' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || usage
printf '%s\n' "$date" | grep -Eq '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' || usage
if [ ! -f "$file" ] || ! grep -q "$pattern" "$file"; then
  echo "on-version.sh: no <release> line in $file" >&2
  exit 2
fi

tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
sed "s|$pattern|<release version=\"$version\" date=\"$date\"/>|" "$file" > "$tmp"
cat "$tmp" > "$file"
printf '%s\n' "$file"
