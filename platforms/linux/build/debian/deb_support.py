"""Helpers shared by the tests of deb.py: constants, a reader of built packages, a fake root for the maintainer scripts."""

import gzip
import io
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path
from unittest import mock

import deb
from test_support import fake_binary


HERE = Path(__file__).resolve().parent
DEB_PY = HERE / "deb.py"
SCRIPTS = HERE / "scripts"
VERSION = "0.3.47"
LICENSE_TEXT = b"Test license text\n"
KEYRING_BYTES = b"\x99\x01\x0d not a real key, only bytes the package must carry verbatim\n"
# Files of the package (path without the leading slash) and their modes.
FILES = {
    "usr/bin/meshtown": 0o755,
    "usr/lib/systemd/system/meshtown.service": 0o644,
    "etc/apt/sources.list.d/meshtown.sources": 0o644,
    "usr/share/keyrings/meshtown.gpg": 0o644,
    "usr/share/doc/meshtown/copyright": 0o644,
}
SCRIPT_NAMES = ("postinst", "prerm", "postrm")
SYSTEMD_RUNNING = "run/systemd/system"
MANUAL_UNIT = "etc/systemd/system/meshtown.service"
DROP_INS = "etc/systemd/system/meshtown.service.d"
TUNNEL_UNIT = "etc/systemd/system/meshtown-tunnel.service"
OPEN_FOLDERS = f"{DROP_INS}/10-open-folders.conf"


class Member:
    def __init__(self, header, body, size):
        self.header, self.body, self.size = header, body, size
        self.name = header[:16].decode().strip()


class Opened:
    """A built .deb opened down to the ar members and both inner tar archives."""

    def __init__(self, path: Path):
        self.path = path
        self.raw = path.read_bytes()
        self.members = self.parse(self.raw)
        self.control_entries, self.control_bodies, self.control_raw_names = untar(self.member("control.tar.gz").body)
        self.data_entries, self.data_bodies, self.data_raw_names = untar(self.member("data.tar.gz").body)

    @staticmethod
    def parse(raw: bytes):
        assert raw[:8] == b"!<arch>\n", "ar magic"
        members, at = [], 8
        while at < len(raw):
            header = raw[at:at + 60]
            assert len(header) == 60 and header[58:60] == b"`\n", f"bad ar header at {at}"
            size = int(header[48:58])
            body = raw[at + 60:at + 60 + size]
            assert len(body) == size, "truncated member"
            at += 60 + size
            if size % 2:
                assert raw[at:at + 1] == b"\n", "odd-sized member is not padded with a newline"
                at += 1
            members.append(Member(header, body, size))
        return members

    def member(self, name):
        return next(m for m in self.members if m.name == name)

    def control_file(self, name):
        return self.control_bodies[f"./{name}"]

    def control_text(self):
        return self.control_file("control").decode()

    def data_file(self, path):
        return self.data_bodies[f"./{path}"]

    def data_file_modes(self):
        return {e.name[2:]: e.mode for e in self.data_entries if e.isfile()}

    def data_dir_modes(self):
        return {"." if e.name == "." else e.name[2:]: e.mode for e in self.data_entries if e.isdir()}


def untar(gz: bytes):
    """(entries, {name: bytes}, raw names exactly as written in the headers)."""
    tar = gzip.decompress(gz)
    raw_names, at = [], 0
    with tarfile.open(fileobj=io.BytesIO(tar), mode="r:") as t:
        entries = t.getmembers()
        bodies = {}
        for e in entries:
            raw_names.append(tar[e.offset:e.offset + 100].split(b"\0", 1)[0].decode())
            if e.isfile():
                bodies[e.name] = t.extractfile(e).read()
    return entries, bodies, raw_names


def tmpdir(test) -> Path:
    path = Path(tempfile.mkdtemp(prefix="debtest-"))
    test.addCleanup(shutil.rmtree, path, ignore_errors=True)
    return path


def prepared(test):
    """Inputs of a build in a fresh directory: binary, keyring, license, empty out directory."""
    class Inputs:
        pass
    inputs = Inputs()
    inputs.tmp = tmpdir(test)
    inputs.binary = fake_binary(inputs.tmp / "bin")
    inputs.keyring = inputs.tmp / "meshtown.gpg"
    inputs.keyring.write_bytes(KEYRING_BYTES)
    inputs.license = inputs.tmp / "LICENSE"
    inputs.license.write_bytes(LICENSE_TEXT)
    inputs.out = inputs.tmp / "out"
    inputs.out.mkdir()
    return inputs


def setup(test, arch="amd64", version=VERSION, with_license=True, binary_bytes=None, with_window=False) -> Opened:
    """A built and opened package; every call gets a directory of its own."""
    inputs = prepared(test)
    if binary_bytes is not None:
        inputs.binary.write_bytes(binary_bytes)
    window = None
    if with_window:
        window = inputs.tmp / "window"
        window.write_bytes(b"window program\n")
    path = deb.build_deb(inputs.binary, version, arch, inputs.out, keyring=inputs.keyring,
                         license_file=inputs.license if with_license else None, window=window)
    return Opened(path)


def source_date_epoch(value):
    """Context manager: SOURCE_DATE_EPOCH set to value, or removed when value is None."""
    env = dict(os.environ)
    env.pop("SOURCE_DATE_EPOCH", None)
    if value is not None:
        env["SOURCE_DATE_EPOCH"] = value
    return mock.patch.dict(os.environ, env, clear=True)


def control_fields(text):
    """Debian control paragraph to {field: value}; continuation lines are joined with newlines."""
    fields, last = {}, None
    for line in text.splitlines():
        if line.startswith(" ") and last:
            fields[last] += "\n" + line[1:]
            continue
        key, _, value = line.partition(": ")
        fields[key] = value
        last = key
    return fields


def deb822(text):
    return {k: v for k, _, v in (line.partition(": ") for line in text.splitlines() if ": " in line)}


def ar_member(name, body):
    header = f"{name:<16}{0:<12}{0:<6}{0:<6}{'100644':<8}{len(body):<10}`\n".encode()
    return header + body + (b"\n" if len(body) % 2 else b"")


def run_cli(inputs, *args):
    cmd = [sys.executable, str(DEB_PY), "--binary", str(inputs.binary), "--out", str(inputs.out),
           "--keyring", str(inputs.keyring), *args]
    return subprocess.run(cmd, capture_output=True, text=True, timeout=60)


def dpkg_deb(*args):
    return subprocess.run(["dpkg-deb", *map(str, args)], capture_output=True, text=True, timeout=60)


class Result:
    def __init__(self, done):
        self.code, self.out, self.err = done.returncode, done.stdout, done.stderr


class Sandbox:
    """A fake root for the maintainer scripts: DPKG_ROOT plus a `systemctl` that only writes a journal.
    `refused_run` is the shell pattern of the arguments that the stub of systemd-run refuses with `run_status`.
    `tunnel_fails`: the program cannot remove the tunnel service; otherwise it removes its unit.
    `reloads_with_open_folders` counts the calls of daemon-reload that found the file 10-open-folders.conf."""

    def __init__(self, test, systemd, manual_unit, fail_verb, tunnel_unit=False, refused_run="", run_status=226,
                 tunnel_fails=True):
        self.base = tmpdir(test)
        self.root = self.base / "root"
        self.root.mkdir()
        self.log = self.base / "systemctl.log"
        self.log.write_text("")
        self.reload_log = self.base / "reload.log"
        self.reload_log.write_text("")
        self.fail_verb = fail_verb or ""
        bin_dir = self.base / "bin"
        bin_dir.mkdir()
        stub = bin_dir / "systemctl"
        stub.write_text('#!/bin/sh\ncase "$*" in *meshtown-probe*) [ "$1" != show ] || cat "$RUN_STATUS"; exit 0 ;; esac\n'
                        'echo "$@" >> "$SYSTEMCTL_LOG"\n'
                        '[ "$1" = daemon-reload ] && [ -e "$OPEN_FOLDERS" ] && echo open >> "$RELOAD_LOG"\n'
                        'for a in "$@"; do [ "$a" = "$FAIL_VERB" ] && exit 1; done\nexit 0\n')
        stub.chmod(0o755)
        for name, text in (("systemd-run", 'case "$*" in *--service-type=oneshot*) ;; *) exit 1 ;; esac\ncase "$*" in ${REFUSED_RUN:-none}) echo "$STATUS" > "$RUN_STATUS"; exit 1 ;; esac'),
                           ("timeout", 'shift; exec "$@"')):
            (bin_dir / name).write_text(f"#!/bin/sh\n{text}\n")
            (bin_dir / name).chmod(0o755)
        self.refused_run, self.run_status = refused_run, run_status
        (self.base / "run-status").write_text("0\n")
        self.bin_dir = bin_dir
        if systemd:
            (self.root / SYSTEMD_RUNNING).mkdir(parents=True)
        if manual_unit:
            (self.root / MANUAL_UNIT).parent.mkdir(parents=True)
            (self.root / MANUAL_UNIT).write_text("[Service]\nExecStart=/bin/true\n")

        self.meshtown_log = self.base / "meshtown.log"
        self.meshtown_log.write_text("")
        if tunnel_unit:
            unit = self.root / TUNNEL_UNIT
            unit.parent.mkdir(parents=True, exist_ok=True)
            unit.write_text("[Service]\n")
        program = self.root / "usr/bin/meshtown"
        program.parent.mkdir(parents=True)
        program.write_text('#!/bin/sh\necho "$@" >> "$MESHTOWN_LOG"\n'
                           + ("exit 1\n" if tunnel_fails else f'rm "$DPKG_ROOT/{TUNNEL_UNIT}"\n'))
        program.chmod(0o755)

    def meshtown_calls(self):
        return [line for line in self.meshtown_log.read_text().splitlines() if line.strip()]

    def run(self, script, *args):
        env = {"PATH": f"{self.bin_dir}:/usr/bin:/bin", "DPKG_ROOT": str(self.root),
               "SYSTEMCTL_LOG": str(self.log), "MESHTOWN_LOG": str(self.meshtown_log), "FAIL_VERB": self.fail_verb,
               "REFUSED_RUN": self.refused_run, "STATUS": str(self.run_status),
               "RUN_STATUS": str(self.base / "run-status"), "RELOAD_LOG": str(self.reload_log), "OPEN_FOLDERS": str(self.root / OPEN_FOLDERS)}
        done = subprocess.run([shutil.which("sh"), str(SCRIPTS / script), *args], env=env,
                              capture_output=True, text=True, timeout=30)
        return Result(done)

    def drop_in(self, name, text):
        path = self.root / DROP_INS / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        return path

    def open_folders(self):
        path = self.root / OPEN_FOLDERS
        return path.read_text() if path.exists() else None

    def reloads_with_open_folders(self):
        return len(self.reload_log.read_text().splitlines())

    def journal(self):
        return [line for line in self.log.read_text().splitlines() if line.strip()]

    def verbs(self):
        return [next(w for w in line.split() if not w.startswith("-")) for line in self.journal()]


def sandbox(test, systemd=True, manual_unit=False, fail_verb=None, tunnel_unit=False, refused_run="",
            run_status=226, tunnel_fails=True) -> Sandbox:
    return Sandbox(test, systemd, manual_unit, fail_verb, tunnel_unit, refused_run, run_status, tunnel_fails)
