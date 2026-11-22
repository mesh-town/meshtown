# Wintun driver library for the Windows builds: sourced with `.` after lib.sh (needs BUILD_ROOT), not run directly.
# The TUN mode of the Windows app loads `wintun.dll` from the directory of the executable, so every Windows
# package (zip archive, installer) carries the amd64 build of it next to meshtown.exe.
#
# Provides:
#   WINTUN_VERSION, WINTUN_SHA256 — the pinned release and the SHA-256 of its official zip.
#   wintun_fetch <out file>       — puts bin/amd64/wintun.dll of the pinned release at <out file>. The zip comes from
#                                   WINTUN_URL (default: the official wintun.net download), is cached under
#                                   $BUILD_ROOT/wintun and must match WINTUN_SHA256: on a mismatch nothing is
#                                   written (a stale <out file> is removed), the exit code is non-zero.

WINTUN_VERSION="0.14.1"
WINTUN_SHA256="07c256185d6ee3652e09fa55c0b673e2624b565e02c4b9091c79ca7d2f24ef51"

# wintun_sha256 <file> — prints the SHA-256 of the file.
wintun_sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

# wintun_fetch <out file>
wintun_fetch() {
  wf_out="$1"
  wf_url="${WINTUN_URL:-https://www.wintun.net/builds/wintun-$WINTUN_VERSION.zip}"
  wf_dir="$BUILD_ROOT/wintun"
  wf_zip="$wf_dir/wintun-$WINTUN_VERSION.zip"
  mkdir -p "$wf_dir" "$(dirname "$wf_out")"
  if [ ! -f "$wf_zip" ] || [ "$(wintun_sha256 "$wf_zip")" != "$WINTUN_SHA256" ]; then
    rm -f "$wf_zip" "$wf_zip.part"
    if ! curl -fsSL --retry 3 -o "$wf_zip.part" "$wf_url"; then
      rm -f "$wf_zip.part" "$wf_out"
      echo "wintun: download failed: $wf_url" >&2
      return 1
    fi
    if [ "$(wintun_sha256 "$wf_zip.part")" != "$WINTUN_SHA256" ]; then
      rm -f "$wf_zip.part" "$wf_out"
      echo "wintun: SHA-256 of the downloaded zip does not match the pinned $WINTUN_SHA256" >&2
      return 1
    fi
    mv "$wf_zip.part" "$wf_zip"
  fi
  rm -f "$wf_out"
  if ! unzip -p "$wf_zip" wintun/bin/amd64/wintun.dll > "$wf_out.part" || [ ! -s "$wf_out.part" ]; then
    rm -f "$wf_out.part"
    echo "wintun: no bin/amd64/wintun.dll in $wf_zip" >&2
    return 1
  fi
  mv "$wf_out.part" "$wf_out"
}
