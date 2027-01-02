"""Running a step of a workflow in bash, with stubs instead of the programs it calls."""

import hashlib
import os
import stat
import subprocess

from workflow_text import step_script


def run_step(root, name, step, env, job=None):
    """Runs the named step of a workflow in the folder `root`; the programs in `root`/bin come first."""
    path = f"{root / 'bin'}:{os.environ['PATH']}"
    return subprocess.run(["bash", "-c", step_script(name, step, job)], cwd=root, env={"PATH": path, **env},
                          capture_output=True, text=True)


def executable(path, text):
    """Writes a program, with the folders above it."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    path.chmod(path.stat().st_mode | stat.S_IXUSR)


def sum_of(text):
    return hashlib.sha256(text.encode()).hexdigest()
