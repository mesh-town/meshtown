"""Selection rules for the `make` checks that run on top of the tests, used by changed_tests.py."""

from __future__ import annotations

import re
from pathlib import Path

BUILD_SCRIPT_DIRS = (".github/workflows/", "platforms/linux/build/", "scripts/checks/")
LINUX_CHECK_SCRIPT = "scripts/checks/linux_check.sh"
CORE_MANIFESTS = ("core/Cargo.toml", "core/engine/Cargo.toml")
LINUX_CFG_RE = re.compile(r'target_os\s*=\s*"linux"')
FEATURE_CFG_RE = re.compile(r"\bcfg(?:_attr)?\(.*\bfeature\s*=")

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

def _wants_features_check(path: str, src) -> bool:
    if path in CORE_MANIFESTS:
        return True
    return path.endswith(".rs") and FEATURE_CFG_RE.search(_text_of(path, src)) is not None

def _select_checks(path: str, src, sel) -> None:
    """The container build (`make linux-check`) and the feature-set pass (`make features-check`) are chosen by
    path and by cfg text of the changed file, on top of the test rules."""
    if _wants_linux_check(path, src):
        sel.linux_check = True
        sel.reasons.append(f"{path} → linux-check")
    if path.startswith("third_party/"):
        sel.fork_tests = True
        sel.reasons.append(f"{path} → test-fork")
    if _wants_features_check(path, src):
        sel.features_check = True
        sel.reasons.append(f"{path} → features-check")
