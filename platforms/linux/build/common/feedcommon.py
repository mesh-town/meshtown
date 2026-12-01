"""What the Keenetic and OpenWrt feed builders share: usage error, release and output checks, shared options,
install script rendering and the README introduction."""
import re
from pathlib import Path


class UsageError(Exception):
    pass


README_INTRO = """**[Mesh Town](https://mesh-town.github.io/)** — reach your home server, NAS or office PC from anywhere: no port
forwarding, no central server, no accounts.

Mesh Town links your own computers, phones and routers directly to each other, so you can open a NAS web
panel, SSH into a home server or connect to a work PC by remote desktop from any network. Free and open source, for
macOS, Windows, Linux, Android and OpenWrt or Keenetic routers. Website:
[mesh-town.github.io](https://mesh-town.github.io/) · source and documentation:
[mesh-town/meshtown](https://github.com/mesh-town/meshtown)."""


def add_feed_args(parser) -> None:
    """The options both feed builders take."""
    parser.add_argument("--out", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--pkg-release", default="1")
    parser.add_argument("--base-url", required=True)
    parser.add_argument("--bin", action="append", default=[], metavar="TRIPLE=PATH")


def render_install(here: Path, base_url) -> str:
    """install.sh.in beside the builder `here`, with the feed address filled in."""
    return (here / "install.sh.in").read_text().replace("@BASE@", base_url.rstrip("/"))


def check_release(args) -> str:
    if not re.fullmatch(r"\d+\.\d+\.\d+", args.version):
        raise UsageError(f"version must be X.Y.Z, got {args.version!r}")
    if not re.fullmatch(r"[0-9]+", args.pkg_release) or int(args.pkg_release) < 1:
        raise UsageError(f"--pkg-release must be an integer > 0, got {args.pkg_release!r}")
    return f"{args.version}-r{int(args.pkg_release)}"


def check_out(args) -> Path:
    out = Path(args.out)
    if out.exists() and (not out.is_dir() or any(out.iterdir())):
        raise UsageError(f"--out {out} exists and is not empty")
    return out
