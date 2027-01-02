"""Checks an already published apt repository against its signed Release."""
import re
from pathlib import Path

from apt_common import RepoError, release_sums, sha
from apt_sign import verify_release

REFUSAL = "do not publish again; find out who changed the repository"


def _refuse(what: str):
    raise RepoError(f"{what}; {REFUSAL}")


def _check_no_links(repo: Path) -> None:
    for path in [repo, *sorted(repo.rglob("*"))]:
        if path.is_symlink():
            _refuse(f"symbolic link: {path.relative_to(repo.parent).as_posix()}")


def _check_signature(stable: Path, pubkey: Path) -> None:
    if not stable.is_dir():
        _refuse("no published release: dists/stable is not a folder")
    try:
        verify_release(stable, pubkey)
    except RepoError as e:
        _refuse(str(e))


def _listed_in(stable: Path, rel: str, digest: str) -> dict:
    """Pool path -> sha256 from one Packages file, which must have the digest that Release gives."""
    index = stable / rel
    if not index.is_file() or sha(index.read_bytes()) != digest:
        _refuse(f"{rel} is missing or does not match Release")
    return dict(re.findall(r"^Filename: (.*)\nSize: \d+\nSHA256: (.*)$", index.read_text(), re.M))


def _listed_debs(stable: Path) -> dict:
    out = {}
    for digest, rel in release_sums((stable / "Release").read_text()):
        if rel.endswith("/Packages"):
            out.update(_listed_in(stable, rel, digest))
    return out


def _check_pool_file(repo: Path, path: Path, listed: dict) -> None:
    name = path.relative_to(repo).as_posix()
    if name not in listed:
        _refuse(f"{name} is not in the published Packages")
    if sha(path.read_bytes()) != listed[name]:
        _refuse(f"{name} does not match the published Packages")


# To change the signing key, make three releases. (1) keys/meshtown.gpg holds both public keys
# (cat old.gpg new.gpg), the old key signs: installed nodes get the new key. (2) Both public keys, the new key signs.
# (3) Only the new public key. The check accepts a signature of any key in the file.
def check_published(repo, pubkey) -> None:
    """Refuses a repository whose pool is not exactly what its signed Release describes."""
    repo = Path(repo)
    _check_no_links(repo)
    files = sorted(p for p in (repo / "pool").rglob("*") if not p.is_dir())
    if not files and not (repo / "dists").exists():
        return  # the first publication
    stable = repo / "dists" / "stable"
    _check_signature(stable, pubkey)
    listed = _listed_debs(stable)
    for path in files:
        _check_pool_file(repo, path, listed)
