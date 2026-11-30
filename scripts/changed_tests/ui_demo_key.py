"""Prints the cache key of the `web_demo` binary used by `make web-check-ui`.

The key is a hash of the Rust files and the Cargo manifests, without `core/web_gui/ui/**` (the page is read from disk
at run time) and without the workspace package version (every merge bumps it). Same key, same binary.
"""

from __future__ import annotations

import hashlib
import os
import subprocess
from pathlib import Path

from cargo_version import _blank, is_cargo_file

PAGE_PREFIX = "core/web_gui/ui/"


def key_files() -> list[str]:
    os.chdir(Path(__file__).resolve().parents[2])
    out = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    names = sorted(set(out.split("\0")) - {""})
    wanted = [n for n in names if n.endswith(".rs") or is_cargo_file(n)]
    return [n for n in wanted if not n.startswith(PAGE_PREFIX) and Path(n).is_file()]


def digest(files: list[str]) -> str:
    h = hashlib.sha256()
    for name in files:
        text = Path(name).read_text(encoding="utf-8", errors="replace")
        body = "\n".join(_blank(name, text)) if is_cargo_file(name) else text
        h.update(name.encode() + b"\0" + body.encode() + b"\0")
    return h.hexdigest()[:16]


if __name__ == "__main__":
    print(digest(key_files()))
