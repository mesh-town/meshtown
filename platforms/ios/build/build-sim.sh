#!/usr/bin/env bash
# Builds the app for the iOS simulator (arm64) without signing.
# Output: $BUILD/ios/sim/MeshTown.app (BUILD defaults to .tmp/build in the repository root).
# Needs: Xcode, xcodegen, and what build-rust.sh needs. It rebuilds the Rust library only when needed.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
IOS="$(cd "$HERE/.." && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
BUILD="${BUILD:-$ROOT/.tmp/build}"
export BUILD
export MESHTOWN_BUILD="$BUILD"
XCF="$BUILD/ios/MeshtownCore.xcframework"
OUT="$BUILD/ios/sim"
START=$SECONDS

# The library is stale when the stamp next to it differs from the git trees of the core, the C interface and the lock file.
stamp_now() { git -C "$ROOT" rev-parse HEAD:core HEAD:platforms/ios/ffi HEAD:Cargo.lock | tr '\n' ' '; }
STAMP="$XCF.stamp"
if [ ! -d "$XCF" ] || [ "$(cat "$STAMP" 2>/dev/null)" != "$(stamp_now)" ]; then
  "$HERE/build-rust.sh"
  stamp_now > "$STAMP"
fi

cd "$IOS"
xcodegen generate --quiet
rm -rf "$OUT"
mkdir -p "$OUT"
xcodebuild -project MeshTown.xcodeproj -scheme MeshTown -configuration Debug \
  -sdk iphonesimulator -arch arm64 -derivedDataPath "$BUILD/ios/derived" \
  CODE_SIGNING_ALLOWED=NO build 2>&1 | tee "$BUILD/ios/xcodebuild.log" | tail -n 5
cp -R "$BUILD/ios/derived/Build/Products/Debug-iphonesimulator/MeshTown.app" "$OUT/"
du -sh "$OUT/MeshTown.app"
echo "built $OUT/MeshTown.app in $((SECONDS - START)) s"
