"""Prints the path of the cached `web_demo` binary used by `make web-check-ui`, and builds it when the key is new.

The key is a hash of every tracked file that can change the binary: all files under `core/` and `third_party/`
except the page (`core/web_gui/ui/**`, read from disk at run time), the e2e files and notes, plus `Makefile`, the
toolchain and cargo config files and the build feature string. Workspace package versions are blanked (every merge
bumps them). Same key, same binary.

Build and copy run under a file lock, so two lanes never build into the shared target at once. The copy goes to
`web_demo.tmp` first and is renamed, so a key never holds a half-written binary.
"""

from __future__ import annotations

import argparse
import fcntl
import hashlib
import os
import subprocess
import sys
from pathlib import Path
from typing import Callable

from cargo_version import _blank, is_cargo_file

SKIP_PREFIXES = ("core/web_gui/ui/", "core/web_gui/e2e/")
TREES = ("core/", "third_party/")
SINGLE_FILES = ("Makefile",)
CONFIG_PREFIXES = ("rust-toolchain", ".cargo/config")


def _tracked(root: Path) -> list[str]:
    out = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        check=True, capture_output=True, text=True, cwd=root,
    ).stdout
    return sorted(set(out.split("\0")) - {""})


def _wanted(name: str) -> bool:
    if name.endswith(".md") or name.startswith(SKIP_PREFIXES):
        return False
    return name.startswith(TREES) or name in SINGLE_FILES or name.startswith(CONFIG_PREFIXES)


def key_files(root: Path) -> list[str]:
    return [n for n in _tracked(root) if _wanted(n) and (root / n).is_file()]


def _body(root: Path, name: str) -> bytes:
    data = (root / name).read_bytes()
    if not is_cargo_file(name):
        return data
    return "\n".join(_blank(name, data.decode("utf-8", errors="replace"))).encode()


def key(root: Path, flags: str) -> str:
    h = hashlib.sha256(b"flags\0" + flags.encode() + b"\0")
    for name in key_files(root):
        h.update(name.encode() + b"\0" + _body(root, name) + b"\0")
    return h.hexdigest()[:16]


def ensure(root: Path, cache: Path, flags: str, build: Callable[[], Path]) -> Path:
    """Returns the binary for the current key; `build()` returns the path of a fresh binary and runs at most once."""
    cache.mkdir(parents=True, exist_ok=True)
    k = key(root, flags)
    out = cache / k / "web_demo"
    if out.exists():
        return out
    with open(cache / ".lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if not out.exists():
            _publish(build(), out)
    return out


def _publish(built: Path, out: Path) -> None:
    out.parent.mkdir(parents=True, exist_ok=True)
    tmp = out.with_name("web_demo.tmp")
    tmp.write_bytes(built.read_bytes())
    tmp.chmod(0o755)
    os.replace(tmp, out)


def build_env(parent: dict[str, str], cache: Path) -> dict[str, str]:
    """The key does not hold the compiler flags, so the build takes none from the caller. `make test-changed` sets
    `-C prefer-dynamic`: a binary built with it needs a library that the copy does not bring."""
    env = {name: value for name, value in parent.items() if name not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")}
    env["CARGO_TARGET_DIR"] = str(cache / "target")
    return env


def cargo_build(root: Path, cache: Path, flags: str) -> Callable[[], Path]:
    def build() -> Path:
        env = build_env(dict(os.environ), cache)
        argv = ["cargo", "build", "--example", "web_demo", "--no-default-features", "--features", flags]
        print("web_demo: building once for a new key", file=sys.stderr)
        subprocess.run(argv, check=True, cwd=root, env=env, stdout=sys.stderr)
        return cache / "target" / "debug" / "examples" / "web_demo"

    return build


def main() -> None:
    parser = argparse.ArgumentParser(prog="ui_demo_bin.py")
    parser.add_argument("--cache", required=True, help="cache directory (UI_DEMO_ROOT)")
    parser.add_argument("--features", required=True, help="cargo feature string of the build")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    cache = Path(args.cache).resolve()
    print(ensure(root, cache, args.features, cargo_build(root, cache, args.features)))


if __name__ == "__main__":
    main()
