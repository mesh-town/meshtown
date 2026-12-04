#!/usr/bin/env bash
# notes_test.sh: checks notes.sh against a throwaway git repository.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
notes="$here/notes.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail() { echo "notes_test: FAIL: $*" >&2; exit 1; }

repo="$tmp/repo"
git init -q "$repo"
cd "$repo"
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com
commit() { git commit -q --allow-empty -m "$1"; }

# version <n> <title>: a branch commit, a merge commit and the "Version" commit, as a merge into main makes them.
version() {
  commit "work for $1"
  commit "Version $1: $2"
}

commit "start"
git tag v0.0.0

two_merges_list_two_titles() {
  version 1 "First change"
  version 2 "Second change"
  git tag v0.0.2
  local got want
  got="$("$notes" v0.0.0 v0.0.2 md)"
  want="$(printf -- '- Second change\n- First change')"
  [ "$got" = "$want" ] || fail "two_merges_list_two_titles: got: $got"
}

no_merges_says_maintenance() {
  commit "plain commit"
  git tag v0.0.3
  local got
  got="$("$notes" v0.0.2 v0.0.3 md)"
  [ "$got" = "- Maintenance release" ] || fail "no_merges_says_maintenance: got: $got"
  got="$("$notes" v0.0.2 v0.0.3 metainfo)"
  [ "$got" = "<description><ul><li>Maintenance release</li></ul></description>" ] ||
    fail "no_merges_says_maintenance: metainfo: $got"
}

metainfo_escapes_ampersand() {
  version 4 'Tom & Jerry <b>'
  git tag v0.0.4
  local got
  got="$("$notes" v0.0.3 v0.0.4 metainfo)"
  [ "$got" = "<description><ul><li>Tom &amp; Jerry &lt;b&gt;</li></ul></description>" ] ||
    fail "metainfo_escapes_ampersand: got: $got"
}

more_than_eight_keeps_eight_newest() {
  local i got
  for i in 11 12 13 14 15 16 17 18 19 20; do
    version "$i" "Title $i"
  done
  git tag v0.0.5
  got="$("$notes" v0.0.4 v0.0.5 md)"
  [ "$(printf '%s\n' "$got" | wc -l | tr -d ' ')" = 8 ] || fail "more_than_eight: lines: $got"
  [ "$(printf '%s\n' "$got" | head -n 1)" = "- Title 20" ] || fail "more_than_eight: first: $got"
  [ "$(printf '%s\n' "$got" | tail -n 1)" = "- Title 13" ] || fail "more_than_eight: last: $got"
}

two_merges_list_two_titles
no_merges_says_maintenance
metainfo_escapes_ampersand
more_than_eight_keeps_eight_newest
echo "notes_test: ok"
