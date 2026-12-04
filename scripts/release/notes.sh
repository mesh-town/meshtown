#!/usr/bin/env bash
# notes.sh <previous-tag> <tag> [md|metainfo]: release notes from the titles of the merges between two tags.
# Each merge into main is a first-parent commit "Version N: <title>". The output lists the titles without the prefix,
# the newest first, at most eight. No titles: "Maintenance release".
#   md        a Markdown list (default)
#   metainfo  <description><ul><li>…</li></ul></description> for the AppStream metainfo file (XML-escaped)
set -euo pipefail

usage() {
  echo "usage: notes.sh <previous-tag> <tag> [md|metainfo]" >&2
  exit 2
}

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
