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
cat > "$tmp/bin/gpg" <<'F'
#!/bin/sh
echo "gpg $*" >> "$CALLS"
case " $* " in
  *" --list-secret-keys "*) echo "fpr:::::::::ABCDEF0123456789:" ;;
  *" --export "*) printf 'fake public key' ;;
esac
F
cat > "$tmp/bin/gpgconf" <<'F'
#!/bin/sh
exit 0
F
chmod +x "$tmp/bin/"*
export CALLS="$tmp/calls"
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

test_update_signs_and_prunes
test_flatpakrepo_and_ref
test_no_key_refuses
echo "flatpak_repo_test: real repo — on Deck (skipped here)"
echo "flatpak_repo_test: ok"
