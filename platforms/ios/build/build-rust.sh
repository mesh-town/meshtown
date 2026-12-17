#!/usr/bin/env bash
# Builds the node library for iOS (device and simulator, arm64) and packs MeshtownCore.xcframework.
# Output: $BUILD/ios/MeshtownCore.xcframework (BUILD defaults to .tmp/build in the repository root).
# Needs: Xcode command line tools, rustup targets aarch64-apple-ios and aarch64-apple-ios-sim.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
BUILD="${BUILD:-$ROOT/.tmp/build}"
OUT="$BUILD/ios"
TARGET_DIR="$OUT"
INCLUDE="$HERE/../ffi/include"
XCF="$OUT/MeshtownCore.xcframework"
START=$SECONDS

# Source paths must not leak into the libraries (panic messages, debug info).
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$ROOT=/src"
export RUSTFLAGS

# Fails when a library still holds the home directory of the build machine.
check_no_home() {
  if strings -a "$1" | grep -q -F "$HOME/"; then
    echo "error: $1 contains build-machine paths" >&2
    exit 1
  fi
}

mkdir -p "$OUT"
for triple in aarch64-apple-ios aarch64-apple-ios-sim; do
  echo "== $triple"
  (cd "$ROOT" && CARGO_TARGET_DIR="$TARGET_DIR" CARGO_PROFILE_RELEASE_PANIC=unwind \
    cargo build --release --locked -p meshtown-ffi-ios --target "$triple")
  check_no_home "$TARGET_DIR/$triple/release/libmeshtown_ffi_ios.a"
done

echo "== xcframework"
rm -rf "$XCF"
xcodebuild -create-xcframework \
  -library "$TARGET_DIR/aarch64-apple-ios/release/libmeshtown_ffi_ios.a" -headers "$INCLUDE" \
  -library "$TARGET_DIR/aarch64-apple-ios-sim/release/libmeshtown_ffi_ios.a" -headers "$INCLUDE" \
  -output "$XCF"
ls -l "$TARGET_DIR"/aarch64-apple-ios*/release/libmeshtown_ffi_ios.a
du -sh "$XCF"
echo "built $XCF in $((SECONDS - START)) s"
