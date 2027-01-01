#!/usr/bin/env python3
"""check_sums.py <dir> <sha256>: compares the downloaded files of a release with the sums of the build.

<sha256> is the sum of the file SHA256SUMS that the build wrote. The file <dir>/SHA256SUMS must have this sum, and
each other file in <dir> must be in it with the same sum. A name in SHA256SUMS without a file in <dir> is not an error.
"""

import hashlib
import re
import sys
from pathlib import Path

SUMS = "SHA256SUMS"
NUMBER = re.compile(r"[0-9a-f]{64}")
LINE = re.compile(r"([0-9a-f]{64}) [ *](.+)")
HOW_TO_GET = (
    "To get the number, run this on your own copy of the build: shasum -a 256 assets-dist/SHA256SUMS. If the release run "
    "made the release, take sums_sha256 from its log: job dist-release, step Checksums. "
    "Do not compute it from a downloaded file."
)


class Refused(Exception):
    """A reason to stop before the files are used."""


def plain_files(folder):
    entries = sorted(folder.iterdir())
    for entry in entries:
        if entry.is_symlink() or not entry.is_file():
            raise Refused(f"{entry.name} is not a plain file")
    return {entry.name: entry for entry in entries}


def trusted_text(files, expected):
    if SUMS not in files:
        raise Refused(f"there is no {SUMS} in the downloaded files")
    data = files[SUMS].read_bytes()
    if hashlib.sha256(data).hexdigest() != expected:
        raise Refused(f"{SUMS} is not the file of this build. {HOW_TO_GET}")
    return data.decode()


def sum_of_line(line):
    found = LINE.fullmatch(line)
    if not found:
        raise Refused(f"{SUMS} has a malformed line: {line!r}")
    return found.group(2), found.group(1)


def check_file(path, sums):
    if path.name not in sums:
        raise Refused(f"{path.name} is not in {SUMS}")
    if hashlib.sha256(path.read_bytes()).hexdigest() != sums[path.name]:
        raise Refused(f"{path.name} does not match its sum in {SUMS}")


def check(folder, expected):
    if not NUMBER.fullmatch(expected):
        raise Refused(f"the sum of {SUMS} must be 64 lowercase hex digits. {HOW_TO_GET}")
    files = plain_files(folder)
    sums = dict(sum_of_line(line) for line in trusted_text(files, expected).splitlines())
    for name, path in files.items():
        if name != SUMS:
            check_file(path, sums)


def main(args):
    if len(args) != 2:
        print("usage: check_sums.py <dir> <sha256>", file=sys.stderr)
        return 2
    try:
        check(Path(args[0]), args[1])
    except Refused as reason:
        print(f"check_sums.py: {reason}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
