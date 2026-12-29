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

# release_file <version> <text>: commits docs/releases/<version>.md.
release_file() {
  mkdir -p docs/releases
  printf '%s' "$2" > "docs/releases/$1.md"
  git add docs/releases
  git commit -q -m "release file $1"
}

release_file_used_for_md() {
  release_file 0.0.6 $'First paragraph.\n\n- one\n- two\n'
  git tag v0.0.6
  local got
  got="$("$notes" v0.0.5 v0.0.6 md)"
  [ "$got" = "$(git show v0.0.6:docs/releases/0.0.6.md)" ] || fail "release_file_used_for_md: got: $got"
}

release_file_metainfo_paragraphs_and_list() {
  release_file 0.0.7 $'Fish & chips\nsecond line.\n\nNext <p>.\n\n- one & two\n- three\n'
  git tag v0.0.7
  local got want
  got="$("$notes" v0.0.6 v0.0.7 metainfo)"
  want="<description><p>Fish &amp; chips second line.</p><p>Next &lt;p&gt;.</p><ul><li>one &amp; two</li><li>three</li></ul></description>"
  [ "$got" = "$want" ] || fail "release_file_metainfo_paragraphs_and_list: got: $got"
}

release_file_newest_in_range() {
  release_file 0.0.8 $'Eight.\n'
  git tag v0.0.8
  local got
  got="$("$notes" v0.0.5 v0.0.8 md)"
  [ "$got" = "Eight." ] || fail "release_file_newest_in_range: got: $got"
  # The file 0.0.6.md is not newer than the previous tag v0.0.6.
  got="$("$notes" v0.0.6 v0.0.7 md)"
  [ "$got" = "$(git show v0.0.7:docs/releases/0.0.7.md)" ] || fail "release_file_newest_in_range: next: $got"
  # No release file in range (all are older than the previous tag): the titles again.
  got="$("$notes" v0.0.8 HEAD md)"
  [ "$got" = "- Maintenance release" ] || fail "release_file_newest_in_range: none: $got"
}

no_release_file_lists_titles() {
  # Older release files exist in the tree, none is in range.
  local got
  got="$("$notes" v0.0.8 HEAD metainfo)"
  [ "$got" = "<description><ul><li>Maintenance release</li></ul></description>" ] ||
    fail "no_release_file_lists_titles: got: $got"
}

# check_fails <name> <file> <previous-tag> <tag>: --check exits with code 1 and names the missing file.
check_fails() {
  local got rc=0
  got="$("$notes" --check "$3" "$4" 2>&1)" || rc=$?
  [ "$rc" = 1 ] || fail "$1: exit code $rc"
  [ "$got" = "no release text: write docs/releases/$2.md" ] || fail "$1: got: $got"
}

# check_passes <name> <previous-tag> <tag>: --check exits with code 0 and prints nothing.
check_passes() {
  local got
  got="$("$notes" --check "$2" "$3" 2>&1)" || fail "$1: exit code $?: $got"
  [ -z "$got" ] || fail "$1: got: $got"
}

check_needs_a_file_in_range() {
  commit "no release file"
  git tag v9.9.9
  # The files up to 0.0.8.md belong to the releases before v9.9.9.
  check_fails check_needs_a_file_in_range 9.9.9 v0.0.8 v9.9.9
  git tag -d v9.9.9 > /dev/null
  release_file 9.9.9 $'Text.\n'
  git tag v9.9.9
  check_passes check_needs_a_file_in_range v0.0.8 v9.9.9
}

check_accepts_a_file_below_the_tag() {
  # Another change reached main after the release file: the tag is higher than the file name.
  release_file 9.9.10 $'Text.\n'
  git tag v9.9.12
  check_passes check_accepts_a_file_below_the_tag v9.9.9 v9.9.12
}

check_refuses_an_empty_file() {
  release_file 9.9.13 $'\n  \n'
  git tag v9.9.13
  check_fails check_refuses_an_empty_file 9.9.13 v9.9.12 v9.9.13
}

check_skips_other_tags_and_the_first_tag() {
  check_passes check_skips_other_tags v9.9.13 HEAD
  check_passes check_skips_the_first_tag "" v0.0.2
}

check_needs_two_tags() {
  local rc=0
  "$notes" --check v9.9.13 2> /dev/null || rc=$?
  [ "$rc" = 2 ] || fail "check_needs_two_tags: exit code $rc"
}

two_merges_list_two_titles
no_merges_says_maintenance
metainfo_escapes_ampersand
more_than_eight_keeps_eight_newest
release_file_used_for_md
release_file_metainfo_paragraphs_and_list
release_file_newest_in_range
no_release_file_lists_titles
check_needs_a_file_in_range
check_accepts_a_file_below_the_tag
check_refuses_an_empty_file
check_skips_other_tags_and_the_first_tag
check_needs_two_tags
echo "notes_test: ok"
