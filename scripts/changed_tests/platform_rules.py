"""Selection rules for the platform crates (`platforms/<os>/`), used by changed_tests.py."""

from __future__ import annotations

import os
import platform

PLATFORM_OSES = ("macos", "windows", "linux")
TRAY_PREFIX = "core/gui/tray/"

def _host_os() -> str:
    override = os.environ.get("CHANGED_TESTS_HOST_OS")
    if override is not None:
        return override
    return {"Darwin": "macos", "Linux": "linux", "Windows": "windows"}.get(platform.system(), "")

def _platform_crate_os(path: str) -> str | None:
    """The OS of a platform crate whose manifest or gui/ tree holds `path`, else None."""
    for name in PLATFORM_OSES:
        if path == f"platforms/{name}/Cargo.toml" or path.startswith(f"platforms/{name}/gui/"):
            return name
    return None

def _select_platform_crate(name: str, sel) -> str:
    if name == _host_os():
        sel.full = True
        return "full (host platform crate)"
    return "no-op (foreign platform crate)"

def _select_host_crate_for_tray(path: str, sel) -> None:
    """The platform crates read the tray texts of the core, so a tray edit also runs the tests of the host crate."""
    host = _host_os()
    if path.startswith(TRAY_PREFIX) and path.endswith(".rs") and host in PLATFORM_OSES:
        sel.platform_crate = f"meshtown-{host}"
