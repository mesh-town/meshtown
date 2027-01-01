#!/usr/bin/env bash
# Builds the node, the tun2proxy bridge and the APK; copies the APK to dist/android/.
# Signing: with MESHTOWN_ANDROID_UNSIGNED=1 the release APK is unsigned (sign_apk.sh signs it), also when a key is set.
# Else with a release key (MESHTOWN_ANDROID_KEYSTORE, _KEYSTORE_PASS, _KEY_ALIAS, optionally _KEY_PASS) the APK is
# release-signed; otherwise it is debug-signed.
# Needs: cargo-ndk, rustup targets aarch64-linux-android and armv7-linux-androideabi, Android SDK + NDK, JDK 17+, git.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
GUI="$HERE/../gui"
if [ ! -x "$GUI/gradlew" ] || [ ! -f "$ROOT/Cargo.toml" ]; then
  echo "Android project not found: $GUI" >&2
  exit 1
fi
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/28.2.13676358}"
if [ -z "${JAVA_HOME:-}" ] && [ -d "/Applications/Android Studio.app/Contents/jbr/Contents/Home" ]; then
  export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
fi
BUILD="${ANDROID_BUILD_DIR:-$ROOT/.tmp/build}"
DIST="${ANDROID_DIST_DIR:-$ROOT/dist/android}"
T2P_REF="${TUN2PROXY_REF:-657a263ecc1fe11be7ebb2ba9b360456df74b77d}" # tun2proxy 0.8.6
# The tun2proxy checkout is a separate crate: it must stay outside the workspace tree.
T2P_SRC="${TUN2PROXY_SRC_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/meshtown/tun2proxy-src}"
JNI_ROOT="$GUI/app/src/main/jniLibs"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"

mkdir -p "$BUILD" "$JNI_ROOT/arm64-v8a" "$JNI_ROOT/armeabi-v7a" "$DIST" "$(dirname "$T2P_SRC")"

# Source paths must not leak into the libraries (panic messages, debug info): the last matching prefix wins,
# so the most specific ones come last.
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$ROOT=/src"
RUSTFLAGS="$RUSTFLAGS --remap-path-prefix=$T2P_SRC=/tun2proxy"
export RUSTFLAGS

# Fails when a library still holds the home directory of the build machine.
check_no_home() {
  if grep -a -q -F "$HOME/" "$1"; then
    echo "error: $1 contains build-machine paths" >&2
    exit 1
  fi
}

echo "== node"
(cd "$ROOT" && CARGO_TARGET_DIR="$BUILD/android" CARGO_PROFILE_RELEASE_PANIC=unwind \
  cargo ndk -t arm64-v8a -t armeabi-v7a -P 24 build --release --locked --no-default-features --features net-hyper)
for pair in arm64-v8a:aarch64-linux-android armeabi-v7a:armv7-linux-androideabi; do
  abi="${pair%%:*}"; triple="${pair##*:}"
  cp "$BUILD/android/$triple/release/meshtown" "$JNI_ROOT/$abi/libmeshtown.so"
  check_no_home "$JNI_ROOT/$abi/libmeshtown.so"
done

echo "== tun2proxy"
if [ ! -d "$T2P_SRC/.git" ]; then
  git clone -q https://github.com/tun2proxy/tun2proxy "$T2P_SRC"
fi
git -C "$T2P_SRC" fetch -q origin "$T2P_REF" 2>/dev/null || true
git -C "$T2P_SRC" checkout -q "$T2P_REF"
(cd "$T2P_SRC" && CARGO_TARGET_DIR="$BUILD/android-t2p" cargo ndk -t arm64-v8a -t armeabi-v7a -P 24 build --release --lib)
for pair in arm64-v8a:aarch64-linux-android armeabi-v7a:armv7-linux-androideabi; do
  abi="${pair%%:*}"; triple="${pair##*:}"
  cp "$BUILD/android-t2p/$triple/release/libtun2proxy.so" "$JNI_ROOT/$abi/libtun2proxy.so"
  check_no_home "$JNI_ROOT/$abi/libtun2proxy.so"
done

echo "== apk"
if [ "${MESHTOWN_ANDROID_UNSIGNED:-}" = 1 ]; then
  # Gradle signs the APK when it sees a key.
  unset MESHTOWN_ANDROID_KEYSTORE MESHTOWN_ANDROID_KEYSTORE_PASS MESHTOWN_ANDROID_KEY_ALIAS MESHTOWN_ANDROID_KEY_PASS
  TASK=assembleRelease; OUT="$GUI/app/build/outputs/apk/release/app-release-unsigned.apk"; NAME="meshtown-$VERSION-unsigned.apk"
elif [ -n "${MESHTOWN_ANDROID_KEYSTORE:-}" ] && [ -n "${MESHTOWN_ANDROID_KEYSTORE_PASS:-}" ] && [ -n "${MESHTOWN_ANDROID_KEY_ALIAS:-}" ]; then
  TASK=assembleRelease; OUT="$GUI/app/build/outputs/apk/release/app-release.apk"; NAME="meshtown-$VERSION.apk"
else
  TASK=assembleDebug; OUT="$GUI/app/build/outputs/apk/debug/app-debug.apk"; NAME="meshtown-$VERSION-debug.apk"
  echo "warning: no release key — debug-signed APK, Play Protect blocks it; not for distribution" >&2
fi
(cd "$GUI" && ./gradlew --no-daemon -q -PnodeVersion="$VERSION" "$TASK")
cp "$OUT" "$DIST/$NAME"
echo "built $DIST/$NAME"
