"""What the modules of the apt repository share: the error, the digest and the reading of a Release file."""
import hashlib
import re


class RepoError(Exception):
    pass


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def release_sums(text: str) -> list:
    """(sha256, path) of each file in the SHA256 section of a Release file."""
    section = text.partition("SHA256:\n")[2]
    return re.findall(r"^ ([0-9a-f]{64}) \d+ (\S+)$", section, re.M)
