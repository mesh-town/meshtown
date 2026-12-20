#!/usr/bin/env bash
# lib_test.sh: checks the shared build helpers in scripts/release/lib.sh against a throwaway workspace tree.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
lib="$here/lib.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() { echo "lib_test: FAIL: $*" >&2; exit 1; }

# make_tree <dir>: a minimal virtual workspace with a core member.
make_tree() {
  mkdir -p "$1/core/node" "$1/core/web_gui/ui"
  printf '[workspace]\nmembers = ["core"]\n\n[workspace.package]\nversion = "1.2.3"\n' > "$1/Cargo.toml"
  printf '# lock\n' > "$1/Cargo.lock"
  printf '[package]\nname = "x"\nversion.workspace = true\n\n[lib]\ncrate-type = ["lib", "dylib"]\n' > "$1/core/Cargo.toml"
  printf 'pub fn f() {}\n' > "$1/core/lib.rs"
  printf 'fn x() {}\n' > "$1/core/node/x.rs"
  printf '<html></html>\n' > "$1/core/web_gui/ui/index.html"
}

# in_lib <root> <script>: runs <script> in a shell that sources lib.sh the way the platform scripts do.
in_lib() {
  local root="$1"
  shift
  ROOT="$root" sh -c ". '$lib'; $*"
}

root="$tmp/tree"
make_tree "$root"

version_from_workspace_package() {
  local got
  got="$(in_lib "$root" 'echo "$VERSION"')"
  [ "$got" = "1.2.3" ] || fail "version_from_workspace_package: got '$got'"
  mkdir -p "$tmp/plain"
  printf '[package]\nname = "p"\nversion = "9.9.9"\n' > "$tmp/plain/Cargo.toml"
  if err="$(in_lib "$tmp/plain" 'echo "$VERSION"' 2>&1)"; then
    fail "version_from_workspace_package: a [package] version was accepted"
  fi
  case "$err" in *'[workspace.package]'*) ;; *) fail "version_from_workspace_package: message: $err" ;; esac
}

root_is_required() {
  if err="$(env -u ROOT sh -c ". '$lib'" 2>&1)"; then fail "root_is_required: sourcing without ROOT passed"; fi
  case "$err" in *scripts/release/lib.sh*) ;; *) fail "root_is_required: message: $err" ;; esac
}

manifest_copy_has_no_crate_type() {
  local out="$tmp/m1" before
  before="$(cat "$root/core/Cargo.toml")"
  in_lib "$root" "build_manifest_no_dylib '$out' >/dev/null"
  ! grep -q 'crate-type' "$out/Cargo.toml" || fail "manifest_copy: crate-type kept"
  [ "$(diff "$root/core/Cargo.toml" "$out/Cargo.toml" | grep -c '^<')" = 1 ] || fail "manifest_copy: not one removed line"
  [ "$(cat "$root/core/Cargo.toml")" = "$before" ] || fail "manifest_copy: source changed"
  [ "$(ls -A "$out")" = Cargo.toml ] || fail "manifest_copy: extra files in the directory"
  mkdir -p "$tmp/bare"
  printf '[workspace]\n[workspace.package]\nversion = "1.0.0"\n' > "$tmp/bare/Cargo.toml"
  if in_lib "$tmp/bare" "build_manifest_no_dylib '$tmp/m2'" 2>/dev/null; then fail "manifest_copy: missing source passed"; fi
}

farm_layout() {
  local farm="$tmp/farm"
  in_lib "$root" "build_farm_no_dylib '$farm' >/dev/null"
  cmp "$root/Cargo.toml" "$farm/Cargo.toml" || fail "farm_layout: root manifest differs"
  [ -L "$farm/Cargo.lock" ] || fail "farm_layout: Cargo.lock is not a link"
  [ -f "$farm/core/Cargo.toml" ] && [ ! -L "$farm/core/Cargo.toml" ] || fail "farm_layout: core manifest is not a plain file"
  ! grep -q 'crate-type' "$farm/core/Cargo.toml" || fail "farm_layout: crate-type kept"
  local item
  for item in lib.rs node web_gui; do
    [ -L "$farm/core/$item" ] || fail "farm_layout: core/$item is not a link"
    [ "$(readlink "$farm/core/$item")" = "$root/core/$item" ] || fail "farm_layout: core/$item points elsewhere"
  done
  for item in src web vendor third_party; do
    [ ! -e "$farm/$item" ] && [ ! -L "$farm/$item" ] || fail "farm_layout: unexpected $item"
  done
}

farm_rerun_drops_stale_entries() {
  local farm="$tmp/farm2"
  in_lib "$root" "build_farm_no_dylib '$farm' >/dev/null"
  ln -s "$root/core/node" "$farm/core/old"
  in_lib "$root" "build_farm_no_dylib '$farm' >/dev/null"
  [ ! -e "$farm/core/old" ] && [ ! -L "$farm/core/old" ] || fail "farm_rerun: stale entry kept"
  [ -f "$root/core/node/x.rs" ] || fail "farm_rerun: source damaged"
}

farm_layout_with_platforms() {
  local tree="$tmp/ptree" farm="$tmp/farm4"
  make_tree "$tree"
  printf '[workspace]\nmembers = ["core", "platforms/macos"]\n\n[workspace.package]\nversion = "1.2.3"\n' > "$tree/Cargo.toml"
  mkdir -p "$tree/platforms/macos/gui" "$tree/platforms/android/build"
  printf '[package]\nname = "meshtown-macos"\nversion.workspace = true\n' > "$tree/platforms/macos/Cargo.toml"
  printf 'pub fn g() {}\n' > "$tree/platforms/macos/gui/lib.rs"
  in_lib "$tree" "build_farm_no_dylib '$farm' >/dev/null"
  [ -d "$farm/platforms/macos" ] && [ ! -L "$farm/platforms/macos" ] || fail "farm_platforms: platform dir is not a real directory"
  [ -f "$farm/platforms/macos/Cargo.toml" ] && [ ! -L "$farm/platforms/macos/Cargo.toml" ] || fail "farm_platforms: manifest is not a plain file"
  cmp "$tree/platforms/macos/Cargo.toml" "$farm/platforms/macos/Cargo.toml" || fail "farm_platforms: manifest differs"
  [ -L "$farm/platforms/macos/gui" ] || fail "farm_platforms: gui is not a link"
  [ ! -e "$farm/platforms/android" ] || fail "farm_platforms: platform without a manifest was copied"
  ! grep -q 'crate-type' "$farm/core/Cargo.toml" || fail "farm_platforms: crate-type kept"
}

farm_layout_with_nested_platform_crate() {
  local tree="$tmp/ntree" farm="$tmp/farm6"
  make_tree "$tree"
  printf '[workspace]\nmembers = ["core", "platforms/demo/ffi"]\n\n[workspace.package]\nversion = "1.2.3"\n' > "$tree/Cargo.toml"
  mkdir -p "$tree/platforms/demo/ffi/src" "$tree/platforms/demo/app"
  printf '[package]\nname = "demo-ffi"\nversion.workspace = true\n' > "$tree/platforms/demo/ffi/Cargo.toml"
  printf 'pub fn f() {}\n' > "$tree/platforms/demo/ffi/src/lib.rs"
  in_lib "$tree" "build_farm_no_dylib '$farm' >/dev/null"
  [ -d "$farm/platforms/demo/ffi" ] && [ ! -L "$farm/platforms/demo/ffi" ] || fail "farm_nested: crate dir is not a real directory"
  cmp "$tree/platforms/demo/ffi/Cargo.toml" "$farm/platforms/demo/ffi/Cargo.toml" || fail "farm_nested: manifest differs"
  [ -L "$farm/platforms/demo/ffi/src" ] || fail "farm_nested: src is not a link"
  [ ! -e "$farm/platforms/demo/app" ] || fail "farm_nested: entry outside the crate was copied"
}

farm_links_third_party() {
  local tree="$tmp/vtree" farm="$tmp/farm5"
  make_tree "$tree"
  mkdir -p "$tree/third_party/vend"
  printf '[package]\nname = "vend"\nversion = "0.2.0"\n' > "$tree/third_party/vend/Cargo.toml"
  in_lib "$tree" "build_farm_no_dylib '$farm' >/dev/null"
  in_lib "$tree" "build_farm_no_dylib '$farm' >/dev/null"
  [ -L "$farm/third_party" ] || fail "farm_third_party: not a link"
  [ "$(readlink "$farm/third_party")" = "$tree/third_party" ] || fail "farm_third_party: points elsewhere"
  [ -f "$farm/third_party/vend/Cargo.toml" ] || fail "farm_third_party: vendored manifest not reachable"
}

farm_links_window() {
  local tree="$tmp/wtree" farm="$tmp/farm6"
  make_tree "$tree"
  mkdir -p "$tree/window/src"
  printf '[package]\nname = "w"\nversion.workspace = true\n' > "$tree/window/Cargo.toml"
  in_lib "$tree" "build_farm_no_dylib '$farm' >/dev/null"
  in_lib "$tree" "build_farm_no_dylib '$farm' >/dev/null"
  [ -L "$farm/window" ] || fail "farm_window: not a link"
  [ "$(readlink "$farm/window")" = "$tree/window" ] || fail "farm_window: points elsewhere"
  [ -f "$farm/window/Cargo.toml" ] || fail "farm_window: manifest not reachable"
}

farm_needs_core() {
  mkdir -p "$tmp/nocore"
  printf '[workspace]\n[workspace.package]\nversion = "1.0.0"\n' > "$tmp/nocore/Cargo.toml"
  if in_lib "$tmp/nocore" "build_farm_no_dylib '$tmp/farm3'" 2>/dev/null; then fail "farm_needs_core: passed without core"; fi
}

wintun_fetch_rejects_bad_hash() {
  local bogus="$tmp/wintun-bogus"
  mkdir -p "$bogus/wintun/bin/amd64"
  printf 'not a driver\n' > "$bogus/wintun/bin/amd64/wintun.dll"
  (cd "$bogus" && python3 -m zipfile -c "$tmp/bogus.zip" wintun)
  local out="$tmp/wintun-out/wintun.dll"
  if WINTUN_URL="file://$tmp/bogus.zip" BUILD_ROOT="$tmp/wintun-cache" \
    ROOT="$root" sh -c ". '$lib'; . '$here/wintun.sh'; wintun_fetch '$out'" 2>/dev/null; then
    fail "wintun_fetch_rejects_bad_hash: accepted a zip with a wrong hash"
  fi
  [ ! -e "$out" ] || fail "wintun_fetch_rejects_bad_hash: the dll was written"
  [ ! -e "$tmp/wintun-cache/wintun/wintun-0.14.1.zip" ] || fail "wintun_fetch_rejects_bad_hash: the bad zip was cached"
}

for t in version_from_workspace_package root_is_required manifest_copy_has_no_crate_type farm_layout farm_layout_with_platforms farm_layout_with_nested_platform_crate \
  farm_rerun_drops_stale_entries farm_links_third_party farm_links_window farm_needs_core wintun_fetch_rejects_bad_hash; do
  "$t"
  echo "ok: $t"
done
