"""A fake root for the tests of the maintainer scripts of the package."""

import shutil
import subprocess

from deb_support import SCRIPTS, tmpdir


SYSTEMD_RUNNING = "run/systemd/system"
MANUAL_UNIT = "etc/systemd/system/meshtown.service"
DROP_INS = "etc/systemd/system/meshtown.service.d"
TUNNEL_UNIT = "etc/systemd/system/meshtown-tunnel.service"
OPEN_FOLDERS = f"{DROP_INS}/10-open-folders.conf"

# Gives the saved status of the probe unit; writes all other calls to the journal.
SYSTEMCTL = """#!/bin/sh
case "$*" in
  *meshtown-probe*)
    [ "$1" != show ] || cat "$RUN_STATUS"
    exit 0 ;;
esac
echo "$@" >> "$SYSTEMCTL_LOG"
if [ "$1" = daemon-reload ] && [ -e "$OPEN_FOLDERS" ]; then
  echo open >> "$RELOAD_LOG"
fi
for a in "$@"; do
  [ "$a" != "$FAIL_VERB" ] || exit 1
done
exit 0
"""

# Starts nothing. Refuses a call that does not wait for the program, and the calls that match $REFUSED_RUN.
SYSTEMD_RUN = """#!/bin/sh
case "$*" in
  *--service-type=oneshot*) ;;
  *) exit 1 ;;
esac
case "$*" in
  ${REFUSED_RUN:-none})
    echo "$STATUS" > "$RUN_STATUS"
    exit 1 ;;
esac
"""

# Runs the command without a time limit.
TIMEOUT = """#!/bin/sh
shift
exec "$@"
"""

# Removes the unit of the tunnel service, or fails when $TUNNEL_FAILS is not empty.
MESHTOWN = """#!/bin/sh
echo "$@" >> "$MESHTOWN_LOG"
[ -z "$TUNNEL_FAILS" ] || exit 1
rm "$TUNNEL_UNIT"
"""


class Result:
    def __init__(self, done):
        self.code, self.out, self.err = done.returncode, done.stdout, done.stderr


class Sandbox:
    """A fake root for the maintainer scripts: DPKG_ROOT plus a `systemctl` that only writes a journal.
    `refused_run` is the shell pattern of the arguments that the stub of systemd-run refuses with `run_status`.
    `tunnel_fails`: the program cannot remove the tunnel service; otherwise it removes its unit.
    `reloads_with_open_folders` counts the calls of daemon-reload that found the file 10-open-folders.conf."""

    def __init__(self, test, *, systemd=True, manual_unit=False, fail_verb="", tunnel_unit=False, refused_run="",
                 run_status=226, tunnel_fails=True):
        self.base = tmpdir(test)
        self.root = self.base / "root"
        self.root.mkdir()
        self.log = self.empty_file("systemctl.log")
        self.reload_log = self.empty_file("reload.log")
        self.meshtown_log = self.empty_file("meshtown.log")
        self.bin_dir = self.base / "bin"
        for name, text in (("systemctl", SYSTEMCTL), ("systemd-run", SYSTEMD_RUN), ("timeout", TIMEOUT)):
            write_program(self.bin_dir / name, text)
        write_program(self.root / "usr/bin/meshtown", MESHTOWN)
        if systemd:
            (self.root / SYSTEMD_RUNNING).mkdir(parents=True)
        if manual_unit:
            self.write(MANUAL_UNIT, "[Service]\nExecStart=/bin/true\n")
        if tunnel_unit:
            self.write(TUNNEL_UNIT, "[Service]\n")
        self.env = self.script_env(fail_verb, refused_run, run_status, tunnel_fails)

    def empty_file(self, name):
        path = self.base / name
        path.write_text("")
        return path

    def script_env(self, fail_verb, refused_run, run_status, tunnel_fails):
        """The environment of a script. The stubs read it too."""
        status_file = self.base / "run-status"
        status_file.write_text("0\n")
        return {
            "PATH": f"{self.bin_dir}:/usr/bin:/bin",
            "DPKG_ROOT": str(self.root),
            "SYSTEMCTL_LOG": str(self.log),
            "RELOAD_LOG": str(self.reload_log),
            "MESHTOWN_LOG": str(self.meshtown_log),
            "OPEN_FOLDERS": str(self.root / OPEN_FOLDERS),
            "TUNNEL_UNIT": str(self.root / TUNNEL_UNIT),
            "RUN_STATUS": str(status_file),
            "FAIL_VERB": fail_verb,
            "REFUSED_RUN": refused_run,
            "STATUS": str(run_status),
            "TUNNEL_FAILS": "1" if tunnel_fails else "",
        }

    def run(self, script, *args):
        done = subprocess.run([shutil.which("sh"), str(SCRIPTS / script), *args], env=self.env,
                              capture_output=True, text=True, timeout=30)
        return Result(done)

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        return path

    def drop_in(self, name, text):
        return self.write(f"{DROP_INS}/{name}", text)

    def open_folders(self):
        path = self.root / OPEN_FOLDERS
        return path.read_text() if path.exists() else None

    def reloads_with_open_folders(self):
        return len(self.reload_log.read_text().splitlines())

    def meshtown_calls(self):
        return written_lines(self.meshtown_log)

    def journal(self):
        return written_lines(self.log)

    def verbs(self):
        return [next(w for w in line.split() if not w.startswith("-")) for line in self.journal()]


def write_program(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    path.chmod(0o755)


def written_lines(path):
    return [line for line in path.read_text().splitlines() if line.strip()]
