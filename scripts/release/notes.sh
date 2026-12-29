#!/usr/bin/env bash
# notes.sh <previous-tag> <tag> [md|metainfo]: release notes from the titles of the merges between two tags.
# notes.sh --check <previous-tag> <tag>: exit code 0 when the release has its own text, 1 when the text is missing.
# Each merge into main is a first-parent commit "Version N: <title>". The output lists the titles without the prefix,
# the newest first, at most eight. No titles: "Maintenance release".
#   md        a Markdown list (default)
#   metainfo  <description>…</description> for the AppStream metainfo file (XML-escaped)
# A release file overrides the titles. The tree of <tag> may hold docs/releases/<X.Y.Z>.md. The script takes the file
# with the highest version V where previous < V <= tag (tags look like vX.Y.Z; a <tag> of another form, such as HEAD,
# has no upper bound). Format md prints the file as is. Format metainfo prints each paragraph (blocks split by an
# empty line) as <p>, and each run of lines that start with "- " as <ul><li>…</li></ul>.
# --check looks for the same file and prints nothing when it finds text in it. It does not check a tag of another form
# or a tag without a previous tag (an empty <previous-tag>).
set -euo pipefail

usage() {
  echo "usage: notes.sh <previous-tag> <tag> [md|metainfo] | notes.sh --check <previous-tag> <tag>" >&2
  exit 2
}

check=""
if [ "${1:-}" = --check ]; then
  [ "$#" -eq 3 ] || usage
  check=1
  shift
fi
if [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
  usage
fi
from="$1"
to="$2"
format="${3:-md}"
case "$format" in md | metainfo) ;; *) usage ;; esac

max=8

# titles: the merge titles between the tags, newest first, at most $max.
titles() {
  git log --first-parent --format=%s "$from..$to" |
    sed -n 's/^Version [0-9][0-9.]*: //p' | awk -v max="$max" 'NR <= max'
}

# xml_escape: escapes & < > in each line of stdin.
xml_escape() {
  sed -e 's/&/\&amp;/g' -e 's/</\&lt;/g' -e 's/>/\&gt;/g'
}

# version_of <tag>: prints X.Y.Z when the tag looks like vX.Y.Z.
version_of() {
  printf '%s\n' "$1" | sed -n 's/^v\([0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*\)$/\1/p'
}

# newer <a> <b>: succeeds when version a is higher than version b.
newer() {
  [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n 1)" = "$1" ]
}

# release_file: prints the name of the newest release file in range, or nothing.
release_file() {
  local low high name v best=""
  low="$(version_of "$from")"
  high="$(version_of "$to")"
  while IFS= read -r name; do
    v="$(printf '%s\n' "$name" | sed -n 's|^docs/releases/\([0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*\)\.md$|\1|p')"
    [ -n "$v" ] || continue
    if [ -n "$low" ] && ! newer "$v" "$low"; then continue; fi
    if [ -n "$high" ] && newer "$v" "$high"; then continue; fi
    if [ -z "$best" ] || newer "$v" "$best"; then best="$v"; fi
  done < <(git ls-tree --name-only "$to" docs/releases/ 2>/dev/null || true)
  printf '%s' "$best"
}

# file_to_metainfo: reads Markdown on stdin, prints the <description> element on one line.
file_to_metainfo() {
  xml_escape | awk '
    function close_list() { if (inlist) { printf "</ul>"; inlist = 0 } }
    function close_par() { if (par != "") { printf "<p>%s</p>", par; par = "" } }
    BEGIN { printf "<description>" }
    /^[[:space:]]*$/ { close_list(); close_par(); next }
    /^- / { close_par(); if (!inlist) { printf "<ul>"; inlist = 1 } printf "<li>%s</li>", substr($0, 3); next }
    { close_list(); par = (par == "" ? $0 : par " " $0) }
    END { close_list(); close_par(); print "</description>" }'
}

# check_text: fails when the release from "$from" to "$to" has no text in its release file.
check_text() {
  local high version
  high="$(version_of "$to")"
  if [ -z "$high" ] || [ -z "$from" ]; then return 0; fi
  version="$(release_file)"
  if [ -n "$version" ] && git show "$to:docs/releases/$version.md" | grep '[^[:space:]]' > /dev/null; then return 0; fi
  echo "no release text: write docs/releases/${version:-$high}.md" >&2
  return 1
}

if [ -n "$check" ]; then
  check_text
  exit 0
fi

version="$(release_file)"
if [ -n "$version" ]; then
  if [ "$format" = md ]; then
    git show "$to:docs/releases/$version.md"
  else
    git show "$to:docs/releases/$version.md" | file_to_metainfo
  fi
  exit 0
fi

list="$(titles)"
if [ -z "$list" ]; then
  list="Maintenance release"
fi

if [ "$format" = md ]; then
  while IFS= read -r line; do
    printf -- '- %s\n' "$line"
  done <<< "$list"
else
  printf '<description><ul>'
  while IFS= read -r line; do
    printf '<li>%s</li>' "$(printf '%s' "$line" | xml_escape)"
  done <<< "$list"
  printf '</ul></description>\n'
fi
