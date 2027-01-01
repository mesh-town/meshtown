#!/bin/sh
# install_test.sh: runs install.sh against a file:// folder with a built archive, with fake uname and systemctl.
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() {
  echo "install_test: FAIL: $*" >&2
  exit 1
}

sha256_of() {
  if command -v sha256sum > /dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

# Tools the script needs, linked into a private PATH so that the real systemctl and uname stay out of it.
tools="$tmp/tools"
mkdir -p "$tools"
for t in sh curl wget tar gzip mktemp sha256sum shasum cp mv mkdir rm find head cut awk grep chmod dirname cat printf; do
  p="$(command -v "$t" 2> /dev/null || true)"
  case "$p" in /*) ln -s "$p" "$tools/$t" ;; esac
done
cat > "$tools/uname" <<'FAKE'
#!/bin/sh
echo "${FAKE_ARCH:-x86_64}"
FAKE
chmod +x "$tools/uname"
cat > "$tmp/systemctl" <<'FAKE'
#!/bin/sh
echo "$*" >> "$SYSTEMCTL_LOG"
FAKE
chmod +x "$tmp/systemctl"

# The served folder: one archive per CPU, a script as the program, SHA256SUMS and the icon.
dist="$tmp/dist"
mkdir -p "$dist"
make_dist() { # make_dist <marker> [window]
  for a in x86_64 aarch64; do
    rm -rf "$tmp/pkg"
    mkdir -p "$tmp/pkg/meshtown-linux-$a"
    printf '#!/bin/sh\necho fake %s %s\n' "$a" "$1" > "$tmp/pkg/meshtown-linux-$a/meshtown"
    chmod +x "$tmp/pkg/meshtown-linux-$a/meshtown"
    if [ "${2:-}" = window ]; then
      printf '#!/bin/sh\necho window %s\n' "$a" > "$tmp/pkg/meshtown-linux-$a/meshtown-window"
      chmod 644 "$tmp/pkg/meshtown-linux-$a/meshtown-window"
    fi
    tar czf "$dist/meshtown-linux-$a.tar.gz" -C "$tmp/pkg" .
  done
  cp "$here/meshtown.svg" "$dist/meshtown.svg"
  : > "$dist/SHA256SUMS"
  for a in x86_64 aarch64; do
    printf '%s  meshtown-linux-%s.tar.gz\n' "$(sha256_of "$dist/meshtown-linux-$a.tar.gz")" "$a" >> "$dist/SHA256SUMS"
  done
}

# run_install <with-systemctl: yes|no> [args]: sets $home, $out and $code.
run_install() {
  with="$1"
  shift
  home="$tmp/home"
  rm -rf "$home"
  mkdir -p "$home"
  run_again "$with" "$@"
}

run_again() {
  with="$1"
  shift
  : > "$tmp/systemctl.log"
  p="$tools"
  if [ "$with" = yes ]; then
    mkdir -p "$tmp/withsys"
    cp "$tmp/systemctl" "$tmp/withsys/systemctl"
    p="$tools:$tmp/withsys"
  fi
  code=0
  out="$(env -i HOME="$home" PATH="$p" SYSTEMCTL_LOG="$tmp/systemctl.log" FAKE_ARCH="${FAKE_ARCH:-x86_64}" \
    MESHTOWN_DIST_URL="file://$dist" MESHTOWN_TUNNEL_UNIT="$tunnel_unit" sh "$here/install.sh" "$@" 2>&1)" || code=$?
}

make_dist one

tunnel_unit="$tmp/meshtown-tunnel.service"
tunnel_command="sudo /usr/local/libexec/meshtown-tunnel tunnel-service uninstall"

# tunnel_program <line>: a unit of the VPN service and a program that runs <line> when it must remove the service.
tunnel_program() {
  : > "$tunnel_unit"
  : > "$tmp/program.log"
  printf '#!/bin/sh\necho "$*" >> "%s"\n%s\n' "$tmp/program.log" "$1" > "$home/.local/bin/meshtown"
}

# The removal ended well and printed the command that removes the VPN service.
expect_tunnel_command() {
  [ "$code" = 0 ] || fail "$1: code $code: $out"
  [ ! -e "$home/.local/bin/meshtown" ] || fail "$1: program stays"
  case "$out" in *"Mesh Town is removed."*"$tunnel_command"*) ;; *) fail "$1: no command: $out" ;; esac
}

test_install_x86_64() {
  run_install yes
  [ "$code" = 0 ] || fail "x86_64: code $code: $out"
  [ -x "$home/.local/bin/meshtown" ] || fail "x86_64: no program"
  [ "$("$home/.local/bin/meshtown")" = "fake x86_64 one" ] || fail "x86_64: wrong program"
  [ -f "$home/.config/systemd/user/meshtown.service" ] || fail "x86_64: no service"
  grep -q "^ExecStart=$home/.local/bin/meshtown run$" "$home/.config/systemd/user/meshtown.service" || fail "x86_64: ExecStart"
  grep -q "^Exec=$home/.local/bin/meshtown$" "$home/.local/share/applications/meshtown.desktop" || fail "x86_64: menu entry"
  [ -f "$home/.local/share/icons/hicolor/scalable/apps/meshtown.svg" ] || fail "x86_64: no icon"
  grep -q -- "--user daemon-reload" "$tmp/systemctl.log" || fail "x86_64: no daemon-reload"
  grep -q -- "--user enable" "$tmp/systemctl.log" || fail "x86_64: no enable"
  grep -q -- "--user restart" "$tmp/systemctl.log" || fail "x86_64: no restart"
}

test_arch_aarch64() {
  FAKE_ARCH=aarch64 run_install yes
  [ "$code" = 0 ] || fail "aarch64: code $code: $out"
  [ "$("$home/.local/bin/meshtown")" = "fake aarch64 one" ] || fail "aarch64: wrong archive"
}

test_arch_unknown() {
  FAKE_ARCH=armv7l run_install yes
  [ "$code" = 1 ] || fail "armv7l: code $code"
  [ -z "$(ls -A "$home")" ] || fail "armv7l: home is not empty"
}

test_bad_checksum() {
  cp "$dist/SHA256SUMS" "$tmp/sums.good"
  # The first digit always changes: a checksum can start with 0 already.
  awk '{ print (substr($1, 1, 1) == "0" ? "1" : "0") substr($1, 2) "  " $2 }' "$tmp/sums.good" > "$dist/SHA256SUMS"
  run_install yes
  cp "$tmp/sums.good" "$dist/SHA256SUMS"
  [ "$code" = 1 ] || fail "bad checksum: code $code"
  case "$out" in *"checksum mismatch"*) ;; *) fail "bad checksum: another reason: $out" ;; esac
  [ -z "$(ls -A "$home")" ] || fail "bad checksum: home is not empty"
}

test_no_systemctl() {
  run_install no
  [ "$code" = 0 ] || fail "no systemctl: code $code: $out"
  [ -x "$home/.local/bin/meshtown" ] || fail "no systemctl: no program"
  case "$out" in *"Start it with: $home/.local/bin/meshtown run"*) ;; *) fail "no systemctl: no run line: $out" ;; esac
}

test_reinstall() {
  run_install yes
  make_dist two
  run_again yes
  make_dist one
  [ "$code" = 0 ] || fail "reinstall: code $code: $out"
  [ "$("$home/.local/bin/meshtown")" = "fake x86_64 two" ] || fail "reinstall: program not replaced"
}

test_uninstall() {
  run_install yes
  mkdir -p "$home/.config/meshtown"
  echo keep > "$home/.config/meshtown/config.json"
  run_again yes --uninstall
  [ "$code" = 0 ] || fail "uninstall: code $code: $out"
  [ ! -e "$home/.local/bin/meshtown" ] || fail "uninstall: program stays"
  [ ! -e "$home/.config/systemd/user/meshtown.service" ] || fail "uninstall: service stays"
  [ ! -e "$home/.local/share/applications/meshtown.desktop" ] || fail "uninstall: menu entry stays"
  [ ! -e "$home/.local/share/icons/hicolor/scalable/apps/meshtown.svg" ] || fail "uninstall: icon stays"
  [ "$(cat "$home/.config/meshtown/config.json")" = keep ] || fail "uninstall: settings lost"
  grep -q -- "disable --now" "$tmp/systemctl.log" || fail "uninstall: no disable"
}

test_window_installed_next_to_binary() {
  make_dist one window
  run_install yes
  make_dist one
  [ "$code" = 0 ] || fail "window: code $code: $out"
  [ -x "$home/.local/bin/meshtown-window" ] || fail "window: not installed or not executable"
  [ "$("$home/.local/bin/meshtown-window")" = "window x86_64" ] || fail "window: wrong program"
  [ ! -e "$home/.local/bin/meshtown-window.new" ] || fail "window: .new stays"
}

test_no_window_in_archive() {
  run_install yes
  [ "$code" = 0 ] || fail "no window: code $code: $out"
  [ ! -e "$home/.local/bin/meshtown-window" ] || fail "no window: a window program appeared"
}

test_uninstall_removes_window() {
  make_dist one window
  run_install yes
  make_dist one
  [ -e "$home/.local/bin/meshtown-window" ] || fail "uninstall window: not installed"
  run_again yes --uninstall
  [ "$code" = 0 ] || fail "uninstall window: code $code: $out"
  [ ! -e "$home/.local/bin/meshtown-window" ] || fail "uninstall window: window stays"
}

test_uninstall_says_when_the_tunnel_service_stays() {
  run_install yes
  tunnel_program "exit 1"
  run_again yes --uninstall
  rm -f "$tunnel_unit"
  expect_tunnel_command "tunnel service stays"
  [ "$(cat "$tmp/program.log")" = "tunnel-service uninstall" ] || fail "tunnel service stays: program not called"
}

test_uninstall_without_the_program_says_so_too() {
  run_install yes
  tunnel_program "exit 0"
  rm "$home/.local/bin/meshtown"
  run_again yes --uninstall
  rm -f "$tunnel_unit"
  expect_tunnel_command "no program"
}

test_uninstall_is_quiet_when_the_service_goes() {
  run_install yes
  tunnel_program "rm '$tunnel_unit'"
  run_again yes --uninstall
  [ "$code" = 0 ] || fail "tunnel service goes: code $code: $out"
  [ ! -e "$tunnel_unit" ] || fail "tunnel service goes: program not called"
  case "$out" in *"$tunnel_command"*) fail "tunnel service goes: $out" ;; esac
}

for t in test_install_x86_64 test_arch_aarch64 test_arch_unknown test_bad_checksum test_no_systemctl test_reinstall test_uninstall test_window_installed_next_to_binary test_no_window_in_archive test_uninstall_removes_window \
  test_uninstall_says_when_the_tunnel_service_stays test_uninstall_without_the_program_says_so_too test_uninstall_is_quiet_when_the_service_goes; do
  "$t"
done
echo "install_test: ok"
