"""A small unzip for the Windows runner, which has no unzip command.

The build uses two forms only:
  unzip.py -p <zip> <member>   write the member to stdout
  unzip.py -Z1 <zip>           list the member names, one per line
"""

import sys
import zipfile


def main(args):
    if len(args) == 3 and args[0] == "-p":
        with zipfile.ZipFile(args[1]) as archive:
            sys.stdout.buffer.write(archive.read(args[2]))
        return 0
    if len(args) == 2 and args[0] == "-Z1":
        with zipfile.ZipFile(args[1]) as archive:
            sys.stdout.buffer.write("".join(name + "\n" for name in archive.namelist()).encode())
        return 0
    sys.stderr.write("unzip.py: use -p <zip> <member> or -Z1 <zip>\n")
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
