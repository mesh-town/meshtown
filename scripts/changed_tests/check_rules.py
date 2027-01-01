"""Selection rules for the `make` checks that run on top of the tests, used by changed_tests.py."""

from __future__ import annotations

import re
from pathlib import Path

BUILD_SCRIPT_DIRS = (".github/workflows/", "platforms/android/build/", "platforms/linux/build/", "scripts/checks/")
LINUX_CHECK_SCRIPT = "scripts/checks/linux_check.sh"
AUDIT_CONFIG = ".cargo/audit.toml"
CORE_MANIFESTS = ("core/Cargo.toml", "core/engine/Cargo.toml")
LINUX_CFG_RE = re.compile(r'target_os\s*=\s*"linux"')
FEATURE_CFG_RE = re.compile(r"\bcfg(?:_attr)?\(.*\bfeature\s*=")
# Folders and files of `core/` outside the library: `make core-check` builds only the library.
OUTSIDE_LIB = ("core/tests/", "core/examples/", "core/cli/main.rs")
ATTRS_RE = r"(?P<attrs>(?:#\[(?:[^\[\]]|\[[^\[\]]*\])*\]\s*)+)(?:pub(?:\([^)]*\))?\s+)?mod\s+"
# A condition that is false without features: names a feature, but not under `not(…)` or `any(…)`.
FEATURE_GATE_RE = re.compile(r"\bcfg\((?!.*\b(?:not|any)\([^)]*\bfeature\s*=).*\bfeature\s*=", re.S)

def _read_text(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8")
    except OSError:
        return ""

def _text_of(path: str, src) -> str:
    return src.texts[path] if path in src.texts else _read_text(Path(path))

def _wants_linux_check(path: str, src) -> bool:
    if path == LINUX_CHECK_SCRIPT:
        return True
    if path.startswith(BUILD_SCRIPT_DIRS):
        return False
    if path.endswith(".md"):
        return False
    if path.startswith("platforms/linux/") or path.rsplit("/", 1)[-1] in ("Cargo.toml", "Cargo.lock"):
        return True
    return path.endswith(".rs") and LINUX_CFG_RE.search(_text_of(path, src)) is not None

def _wants_audit(path: str) -> bool:
    return path in ("Cargo.lock", AUDIT_CONFIG)

def _wants_features_check(path: str, src) -> bool:
    if path in CORE_MANIFESTS:
        return True
    return path.endswith(".rs") and FEATURE_CFG_RE.search(_text_of(path, src)) is not None

def _needs_feature(folder: str, name: str, src) -> bool:
    """True when the parent of module `name` declares it only for a build with some feature."""
    parents = [f"{folder}/lib.rs"] if folder == "core" else [f"{folder}/mod.rs", f"{folder}.rs"]
    declared = re.compile(ATTRS_RE + re.escape(name) + r"\s*;")
    found = (declared.search(_text_of(p, src)) for p in parents)
    return any(m is not None and FEATURE_GATE_RE.search(m["attrs"]) for m in found)

def _built_without_features(path: str, src) -> bool:
    """A library file that `--no-default-features` builds: no module on its path needs a feature.
    A module with no declaration found counts as built: an extra check is better than a missed one."""
    folders = path.removesuffix(".rs").split("/")
    names = [("/".join(folders[:i]), folders[i]) for i in range(1, len(folders))]
    # `x_tests.rs` belongs to `x.rs`, but `mod.rs` may also declare it as a module of its own.
    names.append((names[-1][0], names[-1][1].removesuffix("_tests")))
    return not any(_needs_feature(folder, name, src) for folder, name in names)

def _wants_core_check(path: str, src) -> bool:
    if path in CORE_MANIFESTS:
        return True
    if not path.startswith("core/") or not path.endswith(".rs") or path.startswith(OUTSIDE_LIB):
        return False
    return FEATURE_CFG_RE.search(_text_of(path, src)) is not None or _built_without_features(path, src)

def _select_core_checks(path: str, src, sel) -> None:
    """The checks of the core: the text checks for each `.rs` file, the build without features where it applies."""
    if path.startswith("core/") and path.endswith(".rs"):
        sel.boundary_checks = True
        sel.reasons.append(f"{path} → net-boundary + boundary + headers")
    if _wants_core_check(path, src):
        sel.core_check = True
        sel.reasons.append(f"{path} → core-check")

def _select_checks(path: str, src, sel) -> None:
    """The checks are chosen by path and by cfg text of the changed file, on top of the test rules."""
    _select_core_checks(path, src, sel)
    if _wants_linux_check(path, src):
        sel.linux_check = True
        sel.reasons.append(f"{path} → linux-check")
    if _wants_audit(path):
        sel.audit = True
        sel.reasons.append(f"{path} → audit")
    if path.startswith("third_party/"):
        sel.fork_tests = True
        sel.reasons.append(f"{path} → test-fork")
    if _wants_features_check(path, src):
        sel.features_check = True
        sel.reasons.append(f"{path} → features-check")
