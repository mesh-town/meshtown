#!/bin/sh
# Build the Linux side of the workspace (debug, no packaging) in an Apple `container` (Docker elsewhere): the
# node without tray and the Linux platform crate. A build, not `cargo check`: compiler recursion-limit errors
# ("queries overflow the depth limit") and other Linux-only failures appear in code generation, which
# `cargo check` skips. The build has no debug information (CARGO_PROFILE_DEV_DEBUG=0): no one runs these
# binaries, and without it a pass links several times faster and the cache is about ten times smaller.
#   scripts/checks/linux_check.sh
# Environment:
#   LINUX_CHECK_DIR — persistent cache directory (target, target-tray, cargo registry and git);
#                     default $BUILD_ROOT/linux-check-nodebug, apart from caches built with debug information.
#                     A warm directory makes a pass seconds, not minutes.
#   LINUX_CHECK_MAX_GB — cache size limit, default 50. Cargo never drops artifacts of older source states, so the
#                     directory only grows; under the lock, before the container starts, a directory over the limit
#                     loses the cheapest-to-rebuild parts first (incremental data, then compiled artifacts, then
#                     everything but the lock), one stderr line per step.
#   LINUX_CHECK_IMAGE — Rust image, default rust:1.98-bookworm.
#   LINUX_CHECK_TESTS — test name filters (space separated) for `cargo test --lib` after the build: the tests
#                     that compile only on Linux (socket options, binding to an interface), and the dials with
#                     relay candidates (relayed_dial_tests): the macOS firewall delays the direct path, so a test
#                     where the direct path wins by mistake can pass on a Mac. Default:
#                     limit_unsent_sets_notsent_lowat splice_limits_unsent_on_the_tcp open_target_binds_socket
#                     session_socket_is_bound relayed_dial_tests. Empty value — no tests run.
#                     A red test makes the script fail.
#                     A second run follows with the `tunnel` feature: the modules of the tunnel service that
#                     compile only on Linux (see LINUX_CHECK_TUNNEL_TESTS).
#   LINUX_CHECK_TUNNEL_TESTS — filters (space separated) of that second run. Default: tunnel::service::linux
#                     tunnel::service::real tunnel::service::unix tunnel::elevate tunnel::dns tunnel::run
#                     tunnel::parent tunnel::proc_start commands::vpn. The `cli_vpn` tests of the real binary
#                     follow. Empty value — neither runs; an empty LINUX_CHECK_TESTS skips all test runs.
# The file $DIR/source-tree keeps the source tree of the last pass (see below).
# One pass at a time per cache directory: two containers building into one target directory remove each
# other's artifacts. A second pass waits for the lock `$DIR/.lock`; a lock whose process is gone is taken over.
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DIR="${LINUX_CHECK_DIR:-${BUILD_ROOT:-$ROOT/.tmp/build}/linux-check-nodebug}"
IMAGE="${LINUX_CHECK_IMAGE:-rust:1.98-bookworm}"
if [ -z "${CONTAINER:-}" ]; then
  if [ "$(uname -s)" = Darwin ]; then CONTAINER=container; else CONTAINER=docker; fi
fi
case "$(uname -m)" in
  arm64 | aarch64) ARCH=arm64 ;;
  *) ARCH=amd64 ;;
esac
TESTS="${LINUX_CHECK_TESTS-limit_unsent_sets_notsent_lowat splice_limits_unsent_on_the_tcp open_target_binds_socket session_socket_is_bound relayed_dial_tests}"
# Tests that need root, D-Bus or a real network device are skipped with --skip; none is known today.
TUNNEL_TESTS="${LINUX_CHECK_TUNNEL_TESTS-tunnel::service::linux tunnel::service::real tunnel::service::unix tunnel::elevate tunnel::dns tunnel::run tunnel::parent tunnel::proc_start commands::vpn}"
RUN_TESTS=
if [ -n "$TESTS" ]; then
  RUN_TESTS="s=\$(date +%s)
    CARGO_TARGET_DIR=/target cargo test --locked -p meshtown-core --no-default-features --features net-hyper --lib -- $TESTS
    echo \"linux-check: tests took \$((\$(date +%s) - s)) s\" >&2"
  if [ -n "$TUNNEL_TESTS" ]; then
    RUN_TESTS="$RUN_TESTS
    CARGO_TARGET_DIR=/target cargo test --locked -p meshtown-core --no-default-features --features net-hyper,tunnel --lib -- $TUNNEL_TESTS
    CARGO_TARGET_DIR=/target cargo test --locked -p meshtown-core --no-default-features --features net-hyper,tunnel --test cli_vpn"
  fi
fi
mkdir -p "$DIR/target" "$DIR/target-tray" "$DIR/cargo-registry" "$DIR/cargo-git"
LOCK="$DIR/.lock"
until mkdir "$LOCK" 2>/dev/null; do
  holder="$(cat "$LOCK/pid" 2>/dev/null || true)"
  if [ -n "$holder" ] && ! kill -0 "$holder" 2>/dev/null; then rm -rf "$LOCK"; continue; fi
  [ -n "${waiting:-}" ] || echo "linux-check: $DIR is in use by pid ${holder:-?}, waiting" >&2
  waiting=1
  sleep 5
done
echo $$ >"$LOCK/pid"
trap 'rm -rf "$LOCK"' EXIT
trap 'exit 130' INT TERM
MAX_GB="${LINUX_CHECK_MAX_GB:-50}"
size_gb() { du -sk "$DIR" | awk '{ printf "%d", ($1 + 1048575) / 1048576 }'; }
# Remove the given paths (relative to $DIR) if the cache is still over the limit.
shrink() {
  what="$1"; shift
  gb="$(size_gb)"
  [ "$gb" -gt "$MAX_GB" ] || return 0
  echo "linux-check: cache $gb GB over $MAX_GB GB, removed $what" >&2
  for p in "$@"; do rm -rf "$DIR"/$p; done
}
shrink "incremental data" 'target*/debug/incremental'
shrink "compiled artifacts" 'target*/debug/deps' 'target*/debug/examples' 'target*/debug/.fingerprint' 'target*/debug/build'
shrink "everything but the lock" 'target' 'target-tray' 'cargo-registry' 'cargo-git'
# Cargo marks a crate fresh when its source files are older than its last build. The cache is shared between
# source trees (branches), so a tree with older files would take the artifacts that another tree built. On a
# change of the source tree, remove the fingerprints of the local crates (meshtown-* and third_party/*): cargo
# then builds them again, and keeps the dependencies.
STAMP="$DIR/source-tree"
TREE="$(git -C "$ROOT" rev-parse 'HEAD^{tree}' 2>/dev/null || echo unknown)"
if [ "$(cat "$STAMP" 2>/dev/null || true)" != "$TREE" ]; then
  for name in meshtown $(ls "$ROOT/third_party" 2>/dev/null); do
    for t in target target-tray; do
      [ ! -d "$DIR/$t/debug/.fingerprint" ] || find "$DIR/$t/debug/.fingerprint" -maxdepth 1 -type d -name "$name-*" -exec rm -rf {} +
    done
  done
  echo "$TREE" >"$STAMP"
fi
"$CONTAINER" run --rm --platform "linux/$ARCH" --memory 8g --cpus 4 \
  -v "$ROOT:/src:ro" -w /src \
  -v "$DIR/cargo-registry:/usr/local/cargo/registry" -v "$DIR/cargo-git:/usr/local/cargo/git" \
  -v "$DIR/target:/target" -v "$DIR/target-tray:/target-tray" \
  -e CARGO_TERM_COLOR=never -e CARGO_INCREMENTAL=0 -e CARGO_PROFILE_DEV_DEBUG=0 "$IMAGE" sh -c "
    set -e
    CARGO_TARGET_DIR=/target cargo build --locked --all-targets -p meshtown-core --no-default-features --features net-hyper
    CARGO_TARGET_DIR=/target-tray cargo build --locked --all-targets -p meshtown-linux
    $RUN_TESTS
  "
