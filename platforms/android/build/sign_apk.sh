#!/usr/bin/env bash
# Signs the unsigned release APK of build.sh with the release key.
# Usage: sign_apk.sh <in-dir> <out-dir>
# <in-dir> holds exactly one APK, meshtown-<version>-unsigned.apk. The result is <out-dir>/meshtown-<version>.apk.
# The key: MESHTOWN_ANDROID_KEYSTORE, _KEYSTORE_PASS, _KEY_ALIAS, optionally _KEY_PASS (default: _KEYSTORE_PASS).
# Needs: Android SDK build-tools, JDK 17+.
set -euo pipefail

# SHA-256 of the release certificate. A phone does not update an app to an APK with another certificate.
CERTIFICATE=a46792c056b29a1a276ac12b5ab6607f3869b4411b125a425ae640db51ee9625

fail() {
  echo "error: $*" >&2
  exit 1
}

[ "$#" -eq 2 ] || fail "usage: sign_apk.sh <in-dir> <out-dir>"
IN="$1"
OUT="$2"
[ -s "${MESHTOWN_ANDROID_KEYSTORE:-}" ] || fail "MESHTOWN_ANDROID_KEYSTORE is not a file with a key"
[ -n "${MESHTOWN_ANDROID_KEYSTORE_PASS:-}" ] || fail "MESHTOWN_ANDROID_KEYSTORE_PASS is empty"
[ -n "${MESHTOWN_ANDROID_KEY_ALIAS:-}" ] || fail "MESHTOWN_ANDROID_KEY_ALIAS is empty"
export MESHTOWN_ANDROID_KEYSTORE_PASS
export MESHTOWN_ANDROID_KEY_PASS="${MESHTOWN_ANDROID_KEY_PASS:-$MESHTOWN_ANDROID_KEYSTORE_PASS}"

# A debug APK or a second APK must never get the release signature.
shopt -s nullglob
apks=("$IN"/*.apk)
[ "${#apks[@]}" -eq 1 ] || fail "$IN must hold exactly one APK, it holds ${#apks[@]}"
unsigned="${apks[0]}"
name="${unsigned##*/}"
pattern='^meshtown-[0-9]+\.[0-9]+\.[0-9]+-unsigned\.apk$'
[[ "$name" =~ $pattern ]] || fail "$name is not an unsigned release APK"

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
if [ -z "${JAVA_HOME:-}" ] && [ -d "/Applications/Android Studio.app/Contents/jbr/Contents/Home" ]; then
  export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
fi
tools="$(printf '%s\n' "$ANDROID_HOME"/build-tools/*/ | sort -V | tail -n 1)"
[ -n "$tools" ] || fail "no build-tools in $ANDROID_HOME"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
signed="$work/signed.apk"
"${tools}apksigner" sign --ks "$MESHTOWN_ANDROID_KEYSTORE" --ks-key-alias "$MESHTOWN_ANDROID_KEY_ALIAS" \
  --ks-pass env:MESHTOWN_ANDROID_KEYSTORE_PASS --key-pass env:MESHTOWN_ANDROID_KEY_PASS \
  --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled false --v4-signing-enabled false \
  --out "$signed" "$unsigned"
"${tools}zipalign" -c -P 16 4 "$signed" || fail "the signed APK is not aligned"
report="$("${tools}apksigner" verify --print-certs "$signed")" || fail "the signature does not verify"

# The start of this line differs between versions of apksigner: "Signer #1" or "V2 Signer:".
digests="$(sed -n 's/^.*certificate SHA-256 digest: *//p' <<< "$report")"
[ -n "$digests" ] || fail "apksigner shows no certificate"
others="$(grep -v -x -F "$CERTIFICATE" <<< "$digests" || true)"
[ -z "$others" ] || fail "the APK is signed with another certificate: $others"

mkdir -p "$OUT"
mv "$signed" "$OUT/${name%-unsigned.apk}.apk"
echo "signed $OUT/${name%-unsigned.apk}.apk"
