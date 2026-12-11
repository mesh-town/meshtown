#!/usr/bin/env bash
# Tests of flatpak_repo.sh with fake flatpak and gpg commands that write their calls to a file.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail() { echo "flatpak_repo_test: FAIL: $*" >&2; exit 1; }

mkdir "$tmp/bin"
cat > "$tmp/bin/flatpak" <<'F'
#!/bin/sh
echo "flatpak $*" >> "$CALLS"
F
cat > "$tmp/bin/ostree" <<'F'
#!/bin/sh
echo "ostree $*" >> "$CALLS"
repo="${3#--repo=}"
mkdir -p "$repo" && : > "$repo/config"
F
cat > "$tmp/bin/gpg" <<'F'
#!/bin/sh
echo "gpg $*" >> "$CALLS"
all=" $* "
while [ "$#" -gt 1 ]; do
  if [ "$1" = --homedir ]; then echo "home $2" >> "$HOMES"; fi
  shift
done
case "$all" in
  *" --list-secret-keys "*) [ -n "${FAKE_NO_SECRET:-}" ] || echo "fpr:::::::::ABCDEF0123456789:" ;;
  *" --export "*) printf 'fake public key' ;;
esac
F
cat > "$tmp/bin/gpgconf" <<'F'
#!/bin/sh
exit 0
F
chmod +x "$tmp/bin/"*
export CALLS="$tmp/calls" HOMES="$tmp/home.txt"
export PATH="$tmp/bin:$PATH"
printf 'secret\n' > "$tmp/key.asc"
printf 'bundle\n' > "$tmp/x.flatpak"

run() { : > "$CALLS"; rm -rf "$tmp/out"; mkdir "$tmp/out"; "$here/flatpak_repo.sh" update "$tmp/out/repo" "$tmp/x.flatpak" --key "$1"; }

test_update_signs_and_prunes() {
  run "$tmp/key.asc" > /dev/null
  grep -q '^flatpak build-import-bundle .*--gpg-sign=ABCDEF0123456789 ' "$CALLS" || fail "import without --gpg-sign"
  grep -q '^flatpak build-update-repo .*--gpg-sign=ABCDEF0123456789 .*--prune ' "$CALLS" || fail "update without sign and prune"
  grep -q '^flatpak build-update-repo .*--generate-static-deltas' "$CALLS" || fail "no static deltas"
  grep -q -- '--gpg-homedir=' "$CALLS" || fail "no --gpg-homedir"
}

test_flatpakrepo_and_ref() {
  run "$tmp/key.asc" > /dev/null
  local f gpgkey
  for f in "$tmp/out/meshtown.flatpakrepo" "$tmp/out/io.github.mesh_town.MeshTown.flatpakref"; do
    [ -f "$f" ] || fail "missing $f"
    grep -q '^Url=https://.*/linux/flatpak/repo/$' "$f" || fail "Url in $f"
    gpgkey="$(sed -n 's/^GPGKey=//p' "$f")"
    [ -n "$gpgkey" ] || fail "empty GPGKey in $f"
    [ "$gpgkey" = "$(printf 'fake public key' | base64 | tr -d '\n')" ] || fail "GPGKey is not the exported key in $f"
  done
  grep -q '^RuntimeRepo=https://dl.flathub.org/repo/flathub.flatpakrepo$' "$tmp/out/io.github.mesh_town.MeshTown.flatpakref" || fail "RuntimeRepo"
  grep -q '^Branch=stable$' "$tmp/out/io.github.mesh_town.MeshTown.flatpakref" || fail "Branch"
}

test_no_key_refuses() {
  local code=0
  : > "$CALLS"
  "$here/flatpak_repo.sh" update "$tmp/none/repo" "$tmp/x.flatpak" --key "$tmp/missing.asc" > /dev/null 2>&1 || code=$?
  [ "$code" = 1 ] || fail "exit code $code, want 1"
  [ ! -s "$CALLS" ] || fail "flatpak or gpg called without a key"
  [ ! -e "$tmp/none" ] || fail "the repository was touched"
}

test_first_run_inits_repo() {
  run "$tmp/key.asc" > /dev/null
  local init import
  init="$(grep -n '^ostree init --mode=archive-z2' "$CALLS" | head -1 | cut -d: -f1)"
  import="$(grep -n '^flatpak build-import-bundle' "$CALLS" | head -1 | cut -d: -f1)"
  [ -n "$init" ] && [ -n "$import" ] && [ "$init" -lt "$import" ] || fail "ostree init is not called before the import"
}

test_existing_repo_gets_empty_folders() {
  : > "$CALLS"; rm -rf "$tmp/out"; mkdir -p "$tmp/out/repo"
  : > "$tmp/out/repo/config"
  "$here/flatpak_repo.sh" update "$tmp/out/repo" "$tmp/x.flatpak" --key "$tmp/key.asc" > /dev/null
  ! grep -q '^ostree ' "$CALLS" || fail "ostree called for an existing repository"
  local d
  for d in refs/heads refs/remotes refs/mirrors tmp state extensions objects; do
    [ -d "$tmp/out/repo/$d" ] || fail "empty folder $d is not restored"
  done
}

test_empty_dir_refuses() {
  local code=0
  : > "$CALLS"; rm -rf "$tmp/out"; mkdir -p "$tmp/out/repo"
  "$here/flatpak_repo.sh" update "$tmp/out/repo" "$tmp/x.flatpak" --key "$tmp/key.asc" > /dev/null 2>&1 || code=$?
  [ "$code" = 1 ] || fail "exit code $code, want 1"
  [ ! -s "$CALLS" ] || fail "flatpak or ostree called for a folder without config"
}

test_no_secret_key_refuses() {
  local code=0
  : > "$CALLS"; rm -rf "$tmp/out"; mkdir "$tmp/out"
  FAKE_NO_SECRET=1 "$here/flatpak_repo.sh" update "$tmp/out/repo" "$tmp/x.flatpak" --key "$tmp/key.asc" > /dev/null 2>&1 || code=$?
  [ "$code" = 1 ] || fail "exit code $code, want 1"
  ! grep -q '^flatpak ' "$CALLS" || fail "flatpak called without a secret key"
  [ ! -e "$tmp/out/repo" ] || fail "the repository was created"
}

test_gnupghome_removed() {
  run "$tmp/key.asc" > /dev/null
  local home
  home="$(sed -n 's/^home //p' "$tmp/home.txt" | head -1)"
  [ -n "$home" ] || fail "fake gpg did not record the home"
  [ ! -e "$home" ] || fail "GNUPGHOME is not removed"
}

test_imports_both_arches() {
  : > "$CALLS"; rm -rf "$tmp/out"; mkdir "$tmp/out"
  printf 'arm\n' > "$tmp/a.flatpak"
  "$here/flatpak_repo.sh" update "$tmp/out/repo" "$tmp/x.flatpak" "$tmp/a.flatpak" --key "$tmp/key.asc" > /dev/null
  [ "$(grep -c '^flatpak build-import-bundle' "$CALLS")" = 2 ] || fail "want two imports"
  grep -q "^flatpak build-import-bundle .* $tmp/x.flatpak\$" "$CALLS" || fail "first bundle not imported"
  grep -q "^flatpak build-import-bundle .* $tmp/a.flatpak\$" "$CALLS" || fail "second bundle not imported"
  [ "$(grep -c '^flatpak build-update-repo' "$CALLS")" = 1 ] || fail "want one repository update"
}

test_update_signs_and_prunes
test_imports_both_arches
test_first_run_inits_repo
test_existing_repo_gets_empty_folders
test_empty_dir_refuses
test_no_secret_key_refuses
test_gnupghome_removed
test_flatpakrepo_and_ref
test_no_key_refuses
echo "flatpak_repo_test: real repo — on Deck (skipped here)"
echo "flatpak_repo_test: ok"
