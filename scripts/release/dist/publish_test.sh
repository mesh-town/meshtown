#!/usr/bin/env bash
# publish_test.sh: runs publish.sh against a local bare repository and checks the result.
# Publishes 0.3.8 ... 0.3.13, 0.3.13 again, then only android/ 0.3.14; with gpg also an apt repository in linux/debian/.
# Every folder holds only the files without a version in the name, with the content of the latest publication.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
export MESHTOWN_DIST_PUBLISH_URL="file://$tmp/remote.git"
export GIT_CONFIG_GLOBAL=/dev/null
git init -q --bare -b main "$tmp/remote.git"

fail() { echo "publish_test: FAIL: $*" >&2; exit 1; }

# kinds: folder/stem/ext
kinds=(
  "macos/MeshTown-macos-arm64/zip" "macos/MeshTown-macos-x86_64/zip"
  "windows/meshtown/exe" "windows/meshtown-cli/exe"
  "linux/meshtown-linux-x86_64/tar.gz" "linux/meshtown-linux-aarch64/tar.gz"
  "linux/meshtown-cli-linux-x86_64/tar.gz" "linux/meshtown-cli-linux-aarch64/tar.gz"
  "android/meshtown/apk"
)

# make_src <dir> <version> [folder...]: fake files of the given folders (all by default).
make_src() {
  local dir="$1" v="$2" k folder rest stem ext
  shift 2
  for k in "${kinds[@]}"; do
    folder="${k%%/*}" rest="${k#*/}" stem="${rest%/*}" ext="${rest##*/}"
    if [ "$#" -eq 0 ] || [[ " $* " == *" $folder "* ]]; then
      mkdir -p "$dir/$folder"
      printf 'fake %s %s\n' "$stem" "$v" > "$dir/$folder/$stem-$v.$ext"
    fi
  done
}

publish() { # publish <version> [folder...]
  local v="$1"
  shift
  rm -rf "$tmp/src"
  make_src "$tmp/src" "$v" "$@"
  "$here/publish.sh" "$tmp/src" "$v" > /dev/null
}

sums_check() { # in <dir>
  if command -v sha256sum > /dev/null 2>&1; then
    (cd "$1" && sha256sum -c SHA256SUMS > /dev/null)
  else
    (cd "$1" && shasum -a 256 -c SHA256SUMS > /dev/null)
  fi
}

for v in 0.3.8 0.3.9 0.3.10 0.3.11 0.3.12 0.3.13; do publish "$v"; done
publish 0.3.13
publish 0.3.14 android

clone="$tmp/clone"
git clone -q "$MESHTOWN_DIST_PUBLISH_URL" "$clone"
[ "$(git -C "$clone" rev-list --count HEAD)" = 1 ] || fail "the history must be one commit"
[ "$(git -C "$clone" log -1 --format=%s)" = "meshtown 0.3.14" ] || fail "commit message"
[ "$(git -C "$clone" log -1 --format=%an)" = "Mesh Town" ] || fail "author"
[ "$(cat "$clone/version.txt")" = 0.3.14 ] || fail "version.txt"
[ -f "$clone/README.md" ] || fail "root README.md"
[ -f "$clone/.nojekyll" ] || fail ".nojekyll in the root"

for k in "${kinds[@]}"; do
  folder="${k%%/*}" rest="${k#*/}" stem="${rest%/*}" ext="${rest##*/}"
  d="$clone/$folder"
  [ -f "$d/README.md" ] || fail "$folder/README.md"
  if [ "$folder" = android ]; then newest=0.3.14; else newest=0.3.13; fi
  [ "$(cat "$d/$stem.$ext")" = "fake $stem $newest" ] || fail "$folder/$stem.$ext is not the newest"
  grep -q "$stem.$ext" "$d/README.md" || fail "$folder/README.md lacks $stem.$ext"
done

for folder in macos windows linux android; do
  [ -z "$(find "$clone/$folder" -maxdepth 1 -name '*-[0-9]*.[0-9]*.[0-9]*.*')" ] || fail "versioned names in $folder"
  sums_check "$clone/$folder" || fail "SHA256SUMS in $folder"
  [ "$(grep -c . "$clone/$folder/SHA256SUMS")" = "$(find "$clone/$folder" -maxdepth 1 -type f ! -name SHA256SUMS ! -name README.md | wc -l | tr -d ' ')" ] \
    || fail "SHA256SUMS in $folder does not list every file"
done

for f in install.sh meshtown.svg; do
  [ -s "$clone/linux/$f" ] || fail "linux/$f is missing"
  grep -q "  $f\$" "$clone/linux/SHA256SUMS" || fail "SHA256SUMS in linux lacks $f"
done

# The folders left out of the partial publication are the ones of the 0.3.13 commit.
prev_commit="$(git -C "$clone" rev-parse HEAD)"
publish 0.3.13 macos windows linux
git clone -q "$MESHTOWN_DIST_PUBLISH_URL" "$tmp/again"
for folder in macos windows linux; do
  diff -r "$clone/$folder" "$tmp/again/$folder" > /dev/null || fail "$folder changed by a partial publication"
done
[ "$prev_commit" != "$(git -C "$tmp/again" rev-parse HEAD)" ] || fail "no new commit"
[ "$(cat "$tmp/again/android/meshtown.apk")" = "fake meshtown 0.3.14" ] || fail "android 0.3.14 lost"

# A partial publication leaves the other folders as they were: android has to survive the one above, too.
publish 0.3.15 android
git clone -q "$MESHTOWN_DIST_PUBLISH_URL" "$tmp/last"
diff -r "$tmp/again/macos" "$tmp/last/macos" > /dev/null || fail "macos changed by android 0.3.15"
[ "$(cat "$tmp/last/android/meshtown.apk")" = "fake meshtown 0.3.15" ] || fail "android 0.3.15 missing"

[ -f "$tmp/last/.nojekyll" ] || fail ".nojekyll lost after a partial publication"

# Stray versioned copies are removed from every folder, also from those left out of the publication.
stray_remote="$tmp/stray.git"
git init -q --bare -b main "$stray_remote"
git clone -q "$stray_remote" "$tmp/stray" 2> /dev/null
mkdir -p "$tmp/stray/macos" "$tmp/stray/windows"
printf 'old\n' > "$tmp/stray/macos/MeshTown-macos-arm64-0.3.1.zip"
printf 'old\n' > "$tmp/stray/windows/meshtown-0.3.1.exe"
git -C "$tmp/stray" add -A
git -C "$tmp/stray" -c user.name=t -c user.email=t@example.com commit -q -m seed
git -C "$tmp/stray" push -q origin HEAD:main
MESHTOWN_DIST_PUBLISH_URL="file://$stray_remote" publish 0.3.16 macos
git clone -q "file://$stray_remote" "$tmp/stray-after"
[ ! -e "$tmp/stray-after/macos/MeshTown-macos-arm64-0.3.1.zip" ] || fail "stray versioned copies are removed from macos"
[ ! -e "$tmp/stray-after/windows/meshtown-0.3.1.exe" ] || fail "stray versioned copies are removed from all folders"

# Both packages carry the window program.
window_debs_test() { # window_debs_test <debian-dir>
  local arch
  for arch in amd64 arm64; do
    python3 - "$1/meshtown_$arch.deb" <<'PY' || fail "meshtown_$arch.deb has no meshtown-window"
import gzip, io, sys, tarfile
raw = open(sys.argv[1], "rb").read()
pos = 8
while pos + 60 <= len(raw):
    name = raw[pos:pos + 16].decode().strip().rstrip("/")
    size = int(raw[pos + 48:pos + 58])
    if name == "data.tar.gz":
        names = tarfile.open(fileobj=io.BytesIO(gzip.decompress(raw[pos + 60:pos + 60 + size]))).getnames()
        sys.exit(0 if "./usr/bin/meshtown-window" in names else 1)
    pos += 60 + size + size % 2
sys.exit(1)
PY
  done
}

# Without the window archive build_debs.sh stops and names the missing file.
missing_window_test() {
  local err code=0
  find "$tmp/assets" -name 'meshtown-window-*' -delete
  err="$("$here/build_debs.sh" "$tmp/assets" "$tmp/none" 0.3.13 2>&1)" || code=$?
  [ "$code" != 0 ] || fail "build_debs.sh accepted a missing window archive"
  case "$err" in *missing*meshtown-window*) ;; *) fail "no 'missing' line for the window: $err" ;; esac
}

# The apt repository: linux/debian/ built from fake archives, signed with a throwaway key.
debian_test() {
  local py="$here/../../../platforms/linux/build/debian" keys="$tmp/keys" v arch rust remote head dclone
  mkdir -p "$keys"
  python3 "$py/test_support.py" key "$keys"
  export MESHTOWN_APT_KEY="$keys/secret.asc" MESHTOWN_APT_PUBKEY="$keys/meshtown.gpg"
  remote="$tmp/remote-deb.git"
  git init -q --bare -b main "$remote"
  export MESHTOWN_DIST_PUBLISH_URL="file://$remote"
  deb_publish() { # deb_publish <version> [with-linux-only]
    rm -rf "$tmp/src" "$tmp/assets"
    mkdir -p "$tmp/assets" "$tmp/bin"
    if [ "${2:-}" = partial ]; then
      make_src "$tmp/src" "$1" android
    else
      make_src "$tmp/src" "$1" linux
      for arch in x86_64:x86_64 aarch64:aarch64; do
        rust="${arch%:*}"
        rm -rf "$tmp/bin/pkg"
        mkdir -p "$tmp/bin/pkg/meshtown-$1-$rust-unknown-linux-musl"
        printf '#!/bin/sh\necho fake %s\n' "$1" > "$tmp/bin/pkg/meshtown-$1-$rust-unknown-linux-musl/meshtown"
        chmod +x "$tmp/bin/pkg/meshtown-$1-$rust-unknown-linux-musl/meshtown"
        tar czf "$tmp/assets/meshtown-$1-$rust-unknown-linux-musl.tar.gz" -C "$tmp/bin/pkg" .
        rm -rf "$tmp/bin/wpkg"
        mkdir -p "$tmp/bin/wpkg/meshtown-window-$1-$rust-unknown-linux-gnu"
        printf '#!/bin/sh\necho window %s\n' "$1" > "$tmp/bin/wpkg/meshtown-window-$1-$rust-unknown-linux-gnu/meshtown-window"
        chmod +x "$tmp/bin/wpkg/meshtown-window-$1-$rust-unknown-linux-gnu/meshtown-window"
        tar czf "$tmp/assets/meshtown-window-$1-$rust-unknown-linux-gnu.tar.gz" -C "$tmp/bin/wpkg" .
      done
      "$here/build_debs.sh" "$tmp/assets" "$tmp/src/linux/debian" "$1" > /dev/null
    fi
    "$here/publish.sh" "$tmp/src" "$1" > /dev/null
  }
  for v in 0.3.8 0.3.9 0.3.10 0.3.11 0.3.12 0.3.13; do deb_publish "$v"; done
  dclone="$tmp/dclone"
  git clone -q "$MESHTOWN_DIST_PUBLISH_URL" "$dclone"
  d="$dclone/linux/debian"
  for arch in amd64 arm64; do
    [ "$(ls "$d/pool/main/m/meshtown/"meshtown_*_"$arch".deb | wc -l | tr -d ' ')" = 4 ] || fail "pool has not 4 $arch packages"
    [ -f "$d/pool/main/m/meshtown/meshtown_0.3.13_$arch.deb" ] || fail "pool lacks 0.3.13 $arch"
    [ ! -f "$d/pool/main/m/meshtown/meshtown_0.3.9_$arch.deb" ] || fail "pool keeps 0.3.9 $arch"
    cmp "$d/meshtown_$arch.deb" "$d/pool/main/m/meshtown/meshtown_0.3.13_$arch.deb" || fail "meshtown_$arch.deb is not the newest"
  done
  window_debs_test "$d"
  missing_window_test
  gpgv --keyring "$keys/meshtown.gpg" "$d/dists/stable/InRelease" > /dev/null 2>&1 || fail "InRelease does not verify"
  grep -q "meshtown_0.3.13_amd64.deb" "$d/README.md" || fail "debian/README.md lacks 0.3.13"
  sums_check "$d" || fail "SHA256SUMS in linux/debian"
  sums_check "$dclone/linux" || fail "SHA256SUMS in linux with debian"
  [ -f "$dclone/.nojekyll" ] || fail ".nojekyll in the apt root"
  # A publication without linux/debian/ leaves it as it was.
  deb_publish 0.3.14 partial
  git clone -q "$MESHTOWN_DIST_PUBLISH_URL" "$tmp/dagain"
  diff -r "$d" "$tmp/dagain/linux/debian" > /dev/null || fail "linux/debian changed by a partial publication"
  # No key: refused, the remote does not move.
  head="$(git -C "$remote" rev-parse main)"
  unset MESHTOWN_APT_KEY
  rm -rf "$tmp/src"
  make_src "$tmp/src" 0.3.15 linux
  mkdir -p "$tmp/src/linux/debian"
  cp "$d"/meshtown_amd64.deb "$tmp/src/linux/debian/meshtown_0.3.15_amd64.deb"
  if "$here/publish.sh" "$tmp/src" 0.3.15 > /dev/null 2>&1; then fail "published linux/debian without a key"; fi
  [ "$head" = "$(git -C "$remote" rev-parse main)" ] || fail "the remote moved after a refused publication"
}

if command -v gpg > /dev/null 2>&1 && command -v gpgv > /dev/null 2>&1 && command -v gpgconf > /dev/null 2>&1; then
  debian_test
else
  echo "publish_test: skip debian (no gpg)"
fi

# A Flatpak bundle in linux/flatpak/: refused without a key; with a key it goes through flatpak_repo.sh (here a fake)
# into linux/flatpak/repo/ of the clone, and the bundle itself is not stored.
flatpak_test() {
  local remote="$tmp/remote-fp.git" head fclone="$tmp/fclone" keys="$tmp/fpkeys"
  mkdir -p "$keys" "$tmp/fake"
  printf 'secret\n' > "$keys/secret.asc"
  cat > "$tmp/fake/flatpak_repo.sh" <<'F'
#!/usr/bin/env bash
# fake: records the call, keeps what an earlier call left in the repository
if [ -n "${FAKE_FAIL:-}" ]; then mkdir -p "$2"; echo half > "$2/half"; exit 1; fi
mkdir -p "$2"
if [ -f "$2/marker" ]; then echo again >> "$2/marker"; else echo first > "$2/marker"; fi
echo "$*" > "$2/../call.txt"
F
  chmod +x "$tmp/fake/flatpak_repo.sh"
  git init -q --bare -b main "$remote"
  export MESHTOWN_DIST_PUBLISH_URL="file://$remote"
  export MESHTOWN_FLATPAK_REPO_SCRIPT="$tmp/fake/flatpak_repo.sh"
  unset MESHTOWN_APT_KEY
  rm -rf "$tmp/src"
  make_src "$tmp/src" 0.3.16 linux
  mkdir -p "$tmp/src/linux/flatpak"
  printf 'fake bundle\n' > "$tmp/src/linux/flatpak/meshtown-0.3.16.flatpak"
  head="$(git -C "$remote" rev-parse --verify -q main || echo none)"
  if "$here/publish.sh" "$tmp/src" 0.3.16 > /dev/null 2>&1; then fail "published linux/flatpak without a key"; fi
  [ "$head" = "$(git -C "$remote" rev-parse --verify -q main || echo none)" ] || fail "the remote moved after a refused Flatpak publication"
  export MESHTOWN_APT_KEY="$keys/secret.asc"
  "$here/publish.sh" "$tmp/src" 0.3.16 > /dev/null
  git clone -q "$remote" "$fclone"
  [ "$(cat "$fclone/linux/flatpak/repo/marker")" = first ] || fail "flatpak_repo.sh was not called once"
  grep -q "^update .*/flatpak/repo .*meshtown-0.3.16.flatpak --key $keys/secret.asc\$" "$fclone/linux/flatpak/call.txt" || fail "bad flatpak_repo.sh arguments"
  [ -z "$(find "$fclone" -name '*.flatpak' -not -path '*/.git/*')" ] || fail "a .flatpak file is stored in dist"
  # The next publication starts from the repository of the clone.
  rm -rf "$tmp/src"
  make_src "$tmp/src" 0.3.17 linux
  mkdir -p "$tmp/src/linux/flatpak"
  printf 'fake bundle\n' > "$tmp/src/linux/flatpak/meshtown-0.3.17.flatpak"
  "$here/publish.sh" "$tmp/src" 0.3.17 > /dev/null
  rm -rf "$fclone"
  git clone -q "$remote" "$fclone"
  [ "$(wc -l < "$fclone/linux/flatpak/repo/marker" | tr -d ' ')" = 2 ] || fail "the repository was not taken from the clone"
  # A publication without linux/flatpak/ leaves it as it was.
  rm -rf "$tmp/src"
  make_src "$tmp/src" 0.3.18 linux
  "$here/publish.sh" "$tmp/src" 0.3.18 > /dev/null
  rm -rf "$tmp/fclone2"
  git clone -q "$remote" "$tmp/fclone2"
  diff -r "$fclone/linux/flatpak" "$tmp/fclone2/linux/flatpak" > /dev/null || fail "linux/flatpak changed by a publication without it"
  # A failed Flatpak update: the other systems are published, linux/flatpak/ stays as it was.
  rm -rf "$tmp/src"
  make_src "$tmp/src" 0.3.19 linux
  mkdir -p "$tmp/src/linux/flatpak"
  printf 'fake bundle\n' > "$tmp/src/linux/flatpak/meshtown-0.3.19.flatpak"
  FAKE_FAIL=1 "$here/publish.sh" "$tmp/src" 0.3.19 > /dev/null 2> "$tmp/fail.err" || fail "a Flatpak failure stopped the publication"
  grep -q "the Flatpak repository is not updated" "$tmp/fail.err" || fail "no Flatpak skip line in stderr"
  rm -rf "$tmp/fclone3"
  git clone -q "$remote" "$tmp/fclone3"
  [ "$(cat "$tmp/fclone3/version.txt")" = 0.3.19 ] || fail "version.txt not updated after a Flatpak failure"
  [ -f "$tmp/fclone3/linux/meshtown-linux-x86_64.tar.gz" ] || fail "linux archive missing after a Flatpak failure"
  diff -r "$fclone/linux/flatpak" "$tmp/fclone3/linux/flatpak" > /dev/null || fail "linux/flatpak changed by a failed update"
  unset MESHTOWN_APT_KEY MESHTOWN_FLATPAK_REPO_SCRIPT
}
flatpak_test

# The archive for the install script carries the window program (a Makefile target would be outside this folder).
"$here/add_window_test.sh" > /dev/null || fail "add_window_test"

echo "publish_test: ok"
