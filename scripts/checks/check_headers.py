#!/usr/bin/env python3
"""Checking the headers of source files (`make headers`).

Three rules:
  * A, completeness: a `.rs` file under `core/`, `platforms/` or `window/` that declares child modules (`mod x;`)
    names each child in its header (the leading `//!` lines) inside backticks: as `x`, `x.rs`, `x/`, `x::y`, or by
    a prefix group such as `kinds_*`. Modules under `#[cfg(test)]` or `#[path]` and names ending in `tests` do not count;
  * B, false address: a word in backticks that looks like a file path (`foo.rs`, `dir/foo.ts`, `a/{b,c}.rs`) inside
    a comment of a `.rs` file or of a page file (`core/web_gui/ui/vue/src/`) must exist. A bare name is searched in
    the folder of the file, in the folder of its module (`foo.rs` -> `foo/`) and in every parent folder up to the root.
    A path with `/` is searched the same way, and also as a path tail anywhere in `core/` (in `vue/src/` for the page);
  * C, page header: the first non-empty line of each `.ts`, `.vue` and `.mjs` file in `vue/src/` is a comment
    (in a `.vue` file, the first line after the opening `<script>`, `<template>` or `<style>` tag).
Run: `python3 scripts/checks/check_headers.py [ROOT]`. Exit code: 0 clean (no output), 1 violations (stdout, one per
line: `<file>:<line>: <rule>: <text>`), 2 could not check (stderr).
"""

from __future__ import annotations

import os
import re
import sys
from pathlib import Path, PurePosixPath
from typing import NamedTuple

RUST_ZONES = ("core", "platforms", "window")
PAGE_DIR = "core/web_gui/ui/vue/src"
SKIP_DIRS = {"target", "third_party", "node_modules", ".git", ".tmp", "dist"}
MOD_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([a-z_][a-z0-9_]*)\s*;")
TICK_RE = re.compile(r"`([^`\n]+)`")
WORD_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*\*?")
PATH_RE = re.compile(r"^[\w./*{},-]+\.(?:rs|ts|js|mjs|vue)$")
BLOCK_OPEN_RE = re.compile(r"^<(?:script|template|style)\b[^>]*>$")
COMMENT_STARTS = ("//", "/*", "*", "<!--")
PAGE_EXTS = (".ts", ".vue", ".mjs")


class Violation(NamedTuple):
    file: str
    line: int
    rule: str
    text: str


class CannotCheck(Exception):
    pass


def collect(root: Path) -> list:
    """All files of the checked zones, as paths relative to the root, sorted."""
    found = []
    for zone in RUST_ZONES:
        for base, dirs, names in os.walk(root / zone):
            dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
            found += [Path(base, n).relative_to(root) for n in names]
    return sorted(found)


def header_lines(lines: list) -> list:
    head = []
    for line in lines:
        s = line.strip()
        if s.startswith("//!"):
            head.append(s[3:])
        elif s.startswith("#![") or (s == "" and not head):
            continue
        else:
            break
    return head


def header_words(head: list) -> set:
    words = set()
    for line in head:
        for tick in TICK_RE.findall(line):
            words.update(WORD_RE.findall(tick))
    return words


def is_mentioned(name: str, words: set) -> bool:
    return name in words or any(w.endswith("*") and name.startswith(w[:-1]) for w in words)


def child_modules(lines: list) -> list:
    out, attrs = [], []
    for line in lines:
        s = line.strip()
        if s.startswith("#["):
            attrs.append(s)
            continue
        m = MOD_RE.match(line)
        if m and not skipped_mod(m.group(1), attrs):
            out.append(m.group(1))
        if s and not s.startswith("//"):
            attrs = []
    return out


def skipped_mod(name: str, attrs: list) -> bool:
    return name.endswith("tests") or any("cfg(test)" in a or a.startswith("#[path") for a in attrs)


def check_completeness(rel: Path, lines: list) -> list:
    children = child_modules(lines)
    words = header_words(header_lines(lines))
    missing = [c for c in children if not is_mentioned(c, words)]
    if not missing:
        return []
    return [Violation(str(rel), 1, "A", "header does not name module(s): " + " ".join(missing))]


def expand(pattern: str) -> list:
    m = re.search(r"\{([^}]*)\}", pattern)
    if not m:
        return [pattern]
    out = []
    for part in m.group(1).split(","):
        out += expand(pattern[: m.start()] + part + pattern[m.end():])
    return out


def glob_in(folder: Path, pattern: str) -> bool:
    try:
        return any(folder.glob(pattern))
    except (NotImplementedError, ValueError):
        return False


def tail_match(pattern: str, files: list, zone: str) -> bool:
    return any(
        f.as_posix().startswith(zone + "/") and PurePosixPath(f.as_posix()).match(pattern) for f in files
    )


def address_exists(root: Path, rel: Path, target: str, files: list) -> bool:
    patterns = expand(target)
    folder = (root / rel).parent
    starts = [folder]
    if rel.stem != "mod":
        starts.append(folder / rel.stem)
    while folder != root.parent and folder not in starts[1:]:
        starts.append(folder)
        if folder == root:
            break
        folder = folder.parent
    if any(glob_in(d, p) for d in starts if d.is_dir() for p in patterns):
        return True
    if "/" not in target:
        return False
    zone = PAGE_DIR if rel.as_posix().startswith(PAGE_DIR) else "core"
    return any(tail_match(p, files, zone) for p in patterns)


def check_addresses(root: Path, rel: Path, lines: list, files: list) -> list:
    out = []
    for number, line in enumerate(lines, 1):
        s = line.strip()
        if not s.startswith(COMMENT_STARTS):
            continue
        for tick in TICK_RE.findall(s):
            target = tick.split(":")[0].strip()
            if PATH_RE.match(target) and not target.startswith("/") and not address_exists(root, rel, target, files):
                out.append(Violation(str(rel), number, "B", f"address `{target}` does not exist"))
    return out


def check_page_header(rel: Path, lines: list) -> list:
    stripped = [s.strip() for s in lines if s.strip()]
    if rel.suffix == ".vue" and stripped and BLOCK_OPEN_RE.match(stripped[0]):
        stripped = stripped[1:]
    first = stripped[0] if stripped else ""
    if first.startswith(("//", "/*", "<!--")):
        return []
    return [Violation(str(rel), 1, "C", "first line is not a comment (page file has no header)")]


def is_page(rel: Path) -> bool:
    return rel.as_posix().startswith(PAGE_DIR + "/") and rel.suffix in PAGE_EXTS


def check_file(root: Path, rel: Path, files: list) -> list:
    lines = (root / rel).read_text(errors="replace").splitlines()
    out = []
    if rel.suffix == ".rs":
        out += check_completeness(rel, lines)
    if rel.suffix == ".rs" or is_page(rel):
        out += check_addresses(root, rel, lines, files)
    if is_page(rel):
        out += check_page_header(rel, lines)
    return out


def check_tree(root: Path) -> list:
    if not (root / "core").is_dir():
        raise CannotCheck(f"{root}/core is missing")
    files = collect(root)
    out = []
    for rel in files:
        if rel.suffix == ".rs" or is_page(rel):
            out += check_file(root, rel, files)
    return out


def main(argv: list) -> int:
    root = Path(argv[1] if len(argv) > 1 else ".").resolve()
    try:
        violations = check_tree(root)
    except (CannotCheck, OSError) as err:
        print(f"check_headers: {err}", file=sys.stderr)
        return 2
    for v in sorted(violations):
        print(f"{v.file}:{v.line}: {v.rule}: {v.text}")
    return 1 if violations else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
