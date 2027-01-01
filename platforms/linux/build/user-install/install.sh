#!/bin/sh
# Installs the latest Mesh Town build for Linux into the home folder, without root, and runs the node as a
# systemd user service. Run it again to update. "install.sh --uninstall" removes everything but the settings.
# MESHTOWN_DIST_URL overrides the download folder, MESHTOWN_TUNNEL_UNIT the path of the unit of the VPN service.
set -eu

base="${MESHTOWN_DIST_URL:-https://github.com/mesh-town/meshtown-dist/raw/main/linux}"
bin_dir="${XDG_BIN_HOME:-$HOME/.local/bin}"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
config_dir="${XDG_CONFIG_HOME:-$HOME/.config}"
bin="$bin_dir/meshtown"
window="$bin_dir/meshtown-window"
icon="$data_dir/icons/hicolor/scalable/apps/meshtown.svg"
entry="$data_dir/applications/meshtown.desktop"
unit="$config_dir/systemd/user/meshtown.service"
tunnel_unit="${MESHTOWN_TUNNEL_UNIT:-/etc/systemd/system/meshtown-tunnel.service}"

die() {
  echo "install.sh: $*" >&2
  exit 1
}

have() { command -v "$1" > /dev/null 2>&1; }

has_systemd() { have systemctl; }

if [ "${1:-}" = "--uninstall" ]; then
  if [ -e "$tunnel_unit" ] && [ -x "$bin" ]; then
    "$bin" tunnel-service uninstall || true
  fi
  if has_systemd; then
    systemctl --user disable --now meshtown.service > /dev/null 2>&1 || true
  fi
  rm -f "$bin" "$window" "$unit" "$entry" "$icon"
  if has_systemd; then
    systemctl --user daemon-reload > /dev/null 2>&1 || true
  fi
  echo "Mesh Town is removed."
  echo "Your settings stay in: $config_dir/meshtown"
  if [ -e "$tunnel_unit" ]; then
    echo "The Mesh Town VPN service is still installed. To remove it, run: sudo /usr/local/libexec/meshtown-tunnel tunnel-service uninstall" >&2
  fi
  exit 0
fi
if [ "$#" -ne 0 ]; then
  die "unknown argument: $1"
fi

case "$(uname -m)" in
  x86_64) arch=x86_64 ;;
  aarch64 | arm64) arch=aarch64 ;;
  *) die "unsupported CPU: $(uname -m)" ;;
esac

fetch() { # fetch <url> <file>
  if have curl; then
    curl -fsSL -o "$2" "$1"
  elif have wget; then
    wget -qO "$2" "$1"
  else
    die "curl or wget is needed"
  fi
}

sha256_of() {
  if have sha256sum; then
    sha256sum "$1" | cut -d' ' -f1
  elif have shasum; then
    shasum -a 256 "$1" | cut -d' ' -f1
  else
    die "sha256sum is needed"
  fi
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT HUP INT TERM

name="meshtown-linux-$arch.tar.gz"
fetch "$base/$name" "$tmp/$name" || die "download failed: $base/$name"
fetch "$base/SHA256SUMS" "$tmp/SHA256SUMS" || die "download failed: $base/SHA256SUMS"
want="$(awk -v n="$name" '$2 == n { print $1 }' "$tmp/SHA256SUMS")"
[ -n "$want" ] || die "no checksum for $name"
[ "$want" = "$(sha256_of "$tmp/$name")" ] || die "checksum mismatch for $name"
have_icon=1
fetch "$base/meshtown.svg" "$tmp/meshtown.svg" 2> /dev/null || have_icon=0

mkdir "$tmp/x"
tar xzf "$tmp/$name" -C "$tmp/x"
found="$(find "$tmp/x" -type f -name meshtown | head -n 1)"
[ -n "$found" ] || die "the archive has no meshtown program"

mkdir -p "$bin_dir" "$data_dir/applications" "$config_dir/systemd/user"
cp "$found" "$bin.new"
chmod 755 "$bin.new"
mv -f "$bin.new" "$bin"

# The window program is optional: older archives do not have it.
found_window="$(find "$tmp/x" -type f -name meshtown-window | head -n 1)"
if [ -n "$found_window" ]; then
  cp "$found_window" "$window.new"
  chmod 755 "$window.new"
  mv -f "$window.new" "$window"
fi

if [ "$have_icon" = 1 ]; then
  mkdir -p "$(dirname "$icon")"
  cp "$tmp/meshtown.svg" "$icon"
fi

cat > "$entry" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Mesh Town
Exec=$bin
Icon=meshtown
Categories=Network;
Terminal=false
DESKTOP

cat > "$unit" <<UNIT
[Unit]
Description=Mesh Town node

[Service]
Type=simple
ExecStart=$bin run
Environment=NO_COLOR=1
Restart=on-failure
RestartSec=5

[Install]
WantedBy=default.target
UNIT

if has_systemd; then
  systemctl --user daemon-reload
  systemctl --user enable meshtown.service
  systemctl --user restart meshtown.service
else
  echo "systemd is not available. Start it with: $bin run"
fi

echo "Mesh Town is installed: $bin"
echo "Open the page with: $bin open"
echo "Remove it with: curl -fsSL https://mesh-town.github.io/meshtown-dist/linux/install.sh | sh -s -- --uninstall"
