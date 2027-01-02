"""Signs the Release file of an apt repository with gpg and checks the signature with gpgv."""
import shutil
import subprocess
import tempfile
from pathlib import Path

from apt_common import RepoError


def _gpg(home: Path, *args, tool="gpg", cwd=None) -> str:
    cmd = [tool, "--homedir", str(home)] + (["--batch"] if tool == "gpg" else []) + [str(a) for a in args]
    return subprocess.run(cmd, check=True, capture_output=True, text=True, cwd=cwd).stdout


def _fingerprints(listing: str) -> list:
    out, after_sec = [], False
    for line in listing.splitlines():
        f = line.split(":")
        if f[0] == "sec":
            after_sec = True
        elif f[0] == "fpr" and after_sec:
            out.append(f[9])
            after_sec = False
        elif f[0] in ("ssb", "pub"):
            after_sec = False
    return out


def sign_release(stable: Path, key: Path) -> None:
    home = Path(tempfile.mkdtemp(prefix="mt-gpg-"))
    try:
        _gpg(home, "--import", Path(key).resolve())
        fprs = _fingerprints(_gpg(home, "--with-colons", "--list-secret-keys"))
        if len(fprs) != 1:
            raise RepoError(f"expected one secret key in {key}, found {len(fprs)}")
        sign = ["--yes", "--local-user", fprs[0], "--digest-algo", "SHA512"]
        _gpg(home, *sign, "--clearsign", "-o", stable / "InRelease", stable / "Release")
        _gpg(home, *sign, "--armor", "--detach-sign", "-o", stable / "Release.gpg", stable / "Release")
    finally:
        subprocess.run(["gpgconf", "--homedir", str(home), "--kill", "gpg-agent"], capture_output=True)
        shutil.rmtree(home, ignore_errors=True)


def verify_release(stable: Path, pubkey: Path) -> None:
    home = Path(tempfile.mkdtemp(prefix="mt-gpg-"))
    try:
        for files in (["InRelease"], ["Release.gpg", "Release"]):
            r = subprocess.run(["gpgv", "--homedir", str(home), "--keyring", str(Path(pubkey).resolve()), *files],
                               cwd=stable, capture_output=True, text=True)
            if r.returncode != 0:
                raise RepoError(f"signature check failed for {files[0]}: {r.stderr.strip()}")
    finally:
        shutil.rmtree(home, ignore_errors=True)
