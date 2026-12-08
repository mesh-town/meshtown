#!/usr/bin/env bash
# on-version_test.sh: checks on-version.sh in a throwaway tree.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
script="$here/on-version.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail() { echo "on-version_test: FAIL: $*" >&2; exit 1; }

dir="platforms/linux/build/flatpak"
file="$dir/io.github.mesh_town.MeshTown.metainfo.xml"
cd "$tmp"
mkdir -p "$dir"
printf '<releases>\n  <release version="0.1.0" date="2026-01-01"/>\n</releases>\n' > "$file"

sets_version_and_date() {
  "$script" 1.2.3 2027-02-03 > /dev/null
  grep -q '^  <release version="1.2.3" date="2027-02-03"/>$' "$file" || fail "sets_version_and_date: $(cat "$file")"
}

prints_metainfo_path() {
  local got
  got="$("$script" 1.2.4 2027-02-04)"
  [ "$got" = "$file" ] || fail "prints_metainfo_path: got: $got"
}

bad_args_exit_2_file_untouched() {
  local before code arg
  before="$(cat "$file")"
  for arg in "1.2 2027-01-01" "1.2.3 2027-1-1" "x.y.z 2027-01-01" "1.2.3" "1.2.3 2027-01-01 extra" ""; do
    code=0
    # shellcheck disable=SC2086
    "$script" $arg 2> /dev/null > /dev/null || code=$?
    [ "$code" = 2 ] || fail "bad_args: '$arg' exit $code"
  done
  printf '<releases/>\n' > "$file"
  code=0
  "$script" 1.2.3 2027-01-01 2> /dev/null > /dev/null || code=$?
  [ "$code" = 2 ] || fail "bad_args: no release line exit $code"
  [ "$(cat "$file")" = "<releases/>" ] || fail "bad_args: file changed"
  [ -n "$before" ] || fail "bad_args: setup"
}

sets_version_and_date
prints_metainfo_path
bad_args_exit_2_file_untouched
echo "on-version_test: ok"
