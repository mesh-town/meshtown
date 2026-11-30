"""README.md for the root of the published Keenetic feed: Entware prerequisite, install one-liner, manual setup, removal."""

CODE_REPO = "https://github.com/mesh-town/meshtown"
ENTWARE_HELP = "https://support.keenetic.com/titan/kn-1811/en/20980.html"

TEMPLATE = """# Mesh Town packages for Keenetic (Entware)

**[Mesh Town](https://mesh-town.github.io/)** — reach your home server, NAS or office PC from anywhere: no port
forwarding, no central server, no accounts.

Mesh Town links your own computers, phones and routers directly to each other, so you can open a NAS web
panel, SSH into a home server or connect to a work PC by remote desktop from any network. Free and open source, for
macOS, Windows, Linux, Android and OpenWrt or Keenetic routers. Website:
[mesh-town.github.io](https://mesh-town.github.io/) · source and documentation:
[mesh-town/meshtown](https://github.com/mesh-town/meshtown).

Package feed of [Mesh Town]({code}) for Keenetic routers with [Entware](https://entware.net). CI builds it from the
releases of `github.com/mesh-town/meshtown-dist`. The feed holds only the latest version.

The packages have no signature. Entware does not check signatures.

No one has tested the package on a real KeeneticOS router yet. It ran only on Entware under emulation.

## Before you start

1. Install Entware on the router from its web interface (the "OPKG" component and an Entware package system on a USB
   drive or on the internal storage): [Keenetic help]({help}).
2. Enable SSH access to the router and log in to the Entware shell (`/opt/bin/opkg` must exist).

Architectures: {dirs}. The installer picks yours from `/opt/etc/opkg.conf`.

## Install with one command

On the router, over SSH:

    wget -O- {base}/install.sh | sh

To download over https, `wget` needs TLS support. If the command above fails with an https or SSL error, install `wget` with TLS support:

    opkg update && opkg install ca-certificates wget-ssl && opkg remove wget-nossl

Then run the command above again.

The script itself does the same when the package feed cannot be fetched over https.

## Install by hand

`ARCH` is the last part of the `src/gz entware` address in `/opt/etc/opkg.conf`, for example `mipselsf-k3.4`:

    opkg install ca-certificates wget-ssl
    opkg remove wget-nossl
    mkdir -p /opt/etc/opkg
    echo "src/gz meshtown {base}/$ARCH" > /opt/etc/opkg/meshtown.conf
    opkg update && opkg install meshtown

## Use

The service `/opt/etc/init.d/S99meshtown` starts at boot. Restart it with `/opt/etc/init.d/S99meshtown restart`.

To open the Mesh Town page, use a browser on a computer in the home network (`br0`). Go to `http://<router IP address>:7777/`.

Entware has no process supervisor: if the node crashes, it stays stopped until the next start or reboot.

Mesh Town keeps its data in the folder `/opt/etc/meshtown/`: `config.json` with the town key and the web token. The package never changes this folder, so the data stays after an update or removal.

Update:

    opkg update && opkg upgrade meshtown

Remove (stops the service; the data folder stays, delete it by hand to forget the town):

    opkg remove meshtown

## More

Source, releases and other platforms: [{code}]({code}).
"""


def render_readme(base_url, dirs) -> str:
    return TEMPLATE.format(code=CODE_REPO, help=ENTWARE_HELP, base=base_url.rstrip("/"),
                           dirs=", ".join(f"`{x}`" for x in dirs))
