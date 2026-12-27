# Mesh Town

**Reach your devices from anywhere — no port forwarding, no central server, no accounts.**

**Website: [mesh-town.github.io](https://mesh-town.github.io/)** — what it does, how it works and how to install, on one page.

Mesh Town connects your computers, phones and routers into a town. A town is a private group of computers. Only its members can reach each other. From a café, a train or another country, you can reach the services on them: SSH to a home server, RDP to the office machine, a NAS or a router web panel. To open a shared web interface, set the browser to use the Mesh Town proxy. The browser then sends its traffic through Mesh Town, and the interface is at `http://<device-name>.meshtown`. No public IP to get, no routing to configure, no server to keep running, no account to
create in someone else's service.

![The Mesh Town window on Linux. It shows the devices of a town and which of them are online.](docs/screenshots/linux/town.png)

Mesh Town runs on macOS, Windows, Linux and Android. The same Android APK runs on Android TV and Google TV: use the remote control. Mesh Town also runs on OpenWrt, Keenetic and MikroTik routers. An iPhone, an iPad or another device connects without the Mesh Town app, through the free Hiddify app: see [Phone access](docs/PHONE-ACCESS.md).

**Download:** [Android (APK)](https://github.com/mesh-town/meshtown-dist/raw/main/android/meshtown.apk) ·
[Windows](https://github.com/mesh-town/meshtown-dist/raw/main/windows/meshtown-setup.exe) ·
[macOS](#install) · [Linux](#install) · [routers](#install). Every system and command is in [Install](#install).

**Contents:** [Install](#install) · [Quick start](#quick-start) · [Who it is for](#who-it-is-for) · [Why it fits](#why-it-fits) ·
[How it differs](#how-it-differs) · [Not for you if](#not-for-you-if) · [Several towns](#several-towns-who-sees-what) ·
[Exit node](#also-use-a-member-as-an-exit-node) · [Safety](#safety) · [Limitations](#limitations) · [Building](#building) ·
[Documentation](#documentation)

## Install

This table lists the latest build for every system. The same files are in [meshtown-dist](https://github.com/mesh-town/meshtown-dist);
earlier versions and armv7 or MIPS builds are in its [releases](https://github.com/mesh-town/meshtown-dist/releases).

| System | Command or file |
|---|---|
| macOS | `brew install mesh-town/macos/meshtown`, or a zip from [meshtown-dist](https://github.com/mesh-town/meshtown-dist) |
| Windows | [meshtown-setup.exe](https://github.com/mesh-town/meshtown-dist/raw/main/windows/meshtown-setup.exe) (installer), or [meshtown.exe](https://github.com/mesh-town/meshtown-dist/raw/main/windows/meshtown.exe) (tray, no installation) or [meshtown-cli.exe](https://github.com/mesh-town/meshtown-dist/raw/main/windows/meshtown-cli.exe) |
| Linux (no root) | `curl -fsSL https://mesh-town.github.io/meshtown-dist/linux/install.sh \| sh`. To update, run the command again ([details](docs/INSTALL.md#linux-install-script)) |
| Linux | [x86_64](https://github.com/mesh-town/meshtown-dist/raw/main/linux/meshtown-linux-x86_64.tar.gz) · [aarch64](https://github.com/mesh-town/meshtown-dist/raw/main/linux/meshtown-linux-aarch64.tar.gz) |
| Debian, Ubuntu | [meshtown_amd64.deb](https://mesh-town.github.io/meshtown-dist/linux/debian/meshtown_amd64.deb) · [meshtown_arm64.deb](https://mesh-town.github.io/meshtown-dist/linux/debian/meshtown_arm64.deb), then run `sudo apt install ./meshtown_<arch>.deb`. To update, run `apt upgrade` ([details](docs/INSTALL.md#debian-ubuntu-apt)) |
| Flatpak | `flatpak install --user https://mesh-town.github.io/meshtown-dist/linux/flatpak/io.github.mesh_town.MeshTown.flatpakref`. To update, run `flatpak update`. You can also build from source ([Flatpak](platforms/linux/README.md#flatpak)) |
| Android | [meshtown.apk](https://github.com/mesh-town/meshtown-dist/raw/main/android/meshtown.apk): Open the link on the phone. Open the downloaded file. If Android asks, allow installs from this source. (32-bit and 64-bit ARM, Android 8.0 or newer; the [Android guide](https://mesh-town.github.io/install/android/)) |
| OpenWrt | `wget -O- https://mesh-town.github.io/meshtown-openwrt/install.sh \| sh` |
| Keenetic (Entware) | `wget -O- https://mesh-town.github.io/meshtown-keenetic/install.sh \| sh` |
| MikroTik (RouterOS 7) | container image `ghcr.io/mesh-town/meshtown:latest` ([setup](docs/MIKROTIK.md)) |
| iPhone, iPad, other devices | No Mesh Town app. Use the free Hiddify app and a node that the internet can reach on one TCP port ([Phone access](docs/PHONE-ACCESS.md)) |

On every system, `meshtown` is the build with the tray icon. `meshtown-cli` is the build that runs the node in a terminal. They share settings, so run only one of them at a time. On Linux x86_64 and aarch64, `meshtown-cli` has the VPN mode too (`meshtown-cli vpn on`). The macOS zip and the Windows binary are not signed with a publisher certificate, so the system asks you to confirm the first start. [docs/INSTALL.md](docs/INSTALL.md) explains Gatekeeper (the macOS check of downloaded apps), console-only Linux builds, router details, versioned archives and checksums.

## Quick start

1. [Install](#install) Mesh Town. Run `meshtown` without arguments to open the tray app. In a terminal or on a server, run `meshtown-cli`.
2. Click **Open Mesh Town…** in the tray menu. The Mesh Town window opens. If the window cannot start, Mesh Town opens the page in the browser. You can also use the sign-in link that Mesh Town prints at start (`Mesh Town page: http://127.0.0.1:7777/?token=… or http://192.168.1.5:7777/?token=…`). By default, devices in your local network can open the page too. To allow only this computer, run `meshtown access page localhost`. If the page asks, set a password.
3. If a member gave you an invite, click **Join with an invite**. Otherwise, click **Create a new town**. To join in a terminal, run `meshtown join mesh-invite2-…`. To add more towns, click **Join or create another town** on the page.
4. Open the tab of the town that the person will join. Click **Invite a member**. You get an invite: a single-use string for the next device or person. Only an admin can invite.
5. Open the **Shared ports** tab of the town. To share a port of this computer, click **Share port**. To use a port that a member shared, click **Open on this computer**. When the browser uses the proxy (step 6), a shared web interface is at `http://<device-name>.meshtown`. The tab shows the link.
6. To send traffic through a member, set a browser or a program to use the proxy address `127.0.0.1:1080`. Use `socks5h://` so that the node looks up site names, for example: `curl -x socks5h://127.0.0.1:1080 https://example.com/`. Instead of typing the proxy address, you can give the browser the setup address (PAC): `http://127.0.0.1:1080/proxy.pac`. The setup on the page asks how to use Mesh Town: in one browser, in all apps or as a virtual network. If you turn on **Never open sites directly** (`socks.strict`), sites do not open while Mesh Town is stopped. Without it, sites open directly. See [docs/CONFIG-FILE.md](docs/CONFIG-FILE.md).

Every option, the settings file and the Mesh Town page: [docs/USAGE.md](docs/USAGE.md).

## Who it is for

- **Homelab enthusiasts** — a Raspberry Pi, a NAS or Home Assistant at home, behind a router you can't or don't want
  to open to the internet. Keep them in a town of your own, and share a single port with the family in another.
- **Self-hosters with friends** — a media library, a file share or a game server at home that a few friends
  should reach. Put the server and the friends in a town of their own; your other devices are not in it, so your friends cannot see them. Each friend runs Mesh Town too.
- **Sysadmins** — a few machines at a client's office or at your relatives', each behind its own NAT. One town per
  client: you are an admin in each, the clients never see each other, and a lost laptop is removed in one click.
- **Small teams** — a dev database, an internal web tool or a build machine shared with colleagues, without a cloud
  service in the middle. If the creator is away, a second admin can keep the town working.

## Why it fits

- **No port forwarding, no NAT rules, no public IP.** Nodes find each other and connect directly; nothing on your
  router is opened to the internet. If a direct connection is not possible, another member of your town forwards the traffic. The traffic stays encrypted from end to end.
- **Keeps working when you change networks.** Wi-Fi, mobile data, a hotel network: the node notices the switch and
  reconnects to the other members within seconds. The program closes the connections that are open at that moment and opens them again.
- **No central server.** Nodes meet on the public DHT, a distributed directory that nobody owns. Nothing for you to
  host, no server of ours your town depends on.
- **No accounts.** A town is a secret key and a member list signed by the members. A newcomer joins with a
  single-use invite from a member. No device limit.
- **No root or administrator rights to run.** The proxy needs no virtual network adapter, no kernel driver and no change to the system routes. The node is an ordinary program, and its proxy listens on a port above 1024. Only installing a system
  package (`apt`, the Windows installer) asks for rights once; on Android the app asks for the usual VPN permission.
- **You choose who sees what.** A node can be in several towns — "my devices", "family", "the team" — and a
  device exists only for the members of the towns it is in. Within a town, each port is shared with all members or with chosen members. Admins invite, remove members and make other admins.
- **Web interfaces open by a link.** With the browser using the node's proxy, a router, NAS or home automation panel
  is at `http://<device-name>.meshtown`, no IP addresses to remember.
- **A member can be your exit node.** Set a browser or a program to use the local proxy (SOCKS5 or HTTP). Its traffic then goes to the internet through the connection of a trusted member — see [below](#also-use-a-member-as-an-exit-node).

## How it differs

| The usual way | What it takes | With Mesh Town |
|---|---|---|
| Port forwarding and dynamic DNS | A public IP (not available behind a carrier's NAT), a rule on every router, the service open to the whole internet | Nothing to open: only members reach the port |
| Your own tunnel server | A machine with a public IP, its keys and routing, keeping it up | No server: members connect to each other directly |
| A tunnel or relay service | An account with the provider, your traffic through its servers | No account, no provider in the middle |
| A mesh network with a coordination server | An account or a self-hosted coordination server every device signs in to | The member list lives with the members |

What you give up: Mesh Town connects the ports of programs (TCP and UDP), not whole IP networks. On Windows, macOS and Linux, the virtual network mode also carries programs that cannot use a proxy. See [Limitations](#limitations).

## Not for you if

- you need a whole subnet or a virtual network adapter (a network card that exists only in software). Mesh Town shares only the ports of programs that run on
  the device itself;
- you want to use it on an iPhone or iPad, but no node of your town has a public TCP port, and no router or computer with Mesh Town is on the same Wi‑Fi;
- you want anonymity: the members you invite are trusted, and an exit sees which hosts you connect to through it.

## Several towns: who sees what

A node holds up to 8 towns at once; add one with **Join or create another town** on the page or with `meshtown town create`. In each town the node has its own identity and name, its own member list and its own shared ports. Each town also has its own relay: a member that forwards traffic when two nodes cannot connect directly; members of one
town learn nothing about another — not the devices, not their names, not the ports.

- `home-lab`: the NAS, the home server and your laptop. Nobody else is in it.
- `family`: the same NAS, sharing one port — the photo library. The SSH port stays in `home-lab`.
- `friends`: the home server shares the media library on port 8096 and the game server's port; the friends'
  laptops are in `friends` only, and they see the server and those two ports — not the NAS, not SSH.
- `contractor`: your office PC and the contractor's laptop, one shared port. When the job ends, an admin removes the
  laptop; the key does not change, and your other towns never knew the contractor existed.

Whoever creates a town is its first admin. Only admins invite (single-use invites, valid for a day), remove a member, make another member an admin or delete the town for everyone. Make a second admin soon. Everyone else sees the member list and uses the town. A node's towns share the local proxy and its exit choice. They do not share anything else.

## Also: use a member as an exit node

A member can let the others send traffic out through its internet connection. Set a browser or a program to use the local proxy `127.0.0.1:1080` (SOCKS5 and HTTP on one port). Its connections then leave from the IP address of that member. Use this, for example, to reach a service that accepts connections only from your office or home IP address. Any member can act as an exit
node, serving only members of its town. SOCKS5 carries UDP too (`UDP ASSOCIATE`), so QUIC and voice calls can
go out the same way. To use a member as an exit, click its tile in **Choose an exit** on the Home page.

## Safety

- **Members are trusted.** A member can use your shared ports and, if you are an exit, your connection. Invite only
  people you trust. A town admin can remove a lost device. The town key does not need to change.
- **A town is a boundary.** A member of one of your towns sees nothing of the others. For a device only you
  should reach, use a town nobody else is in.
- **Keep the town key and `config.json` private.** The key alone does not make a node a member, but it shows the town's records in the DHT. Give the key to the node in `MESHTOWN_KEY` or in the settings file. Do not put the key in a command line.
- **An exit lends your IP address** and sees which hosts members connect to. Turn it off with `--no-exit` or on the
  Mesh Town page.
- **The Mesh Town page is not encrypted (plain HTTP).** By default, every device on your local network can open it. On a network you do not trust, run `meshtown access page localhost`. Never share the page port.

More in [SECURITY.md](SECURITY.md).

## Limitations

- Mesh Town shares the ports of programs (TCP and UDP) on the device itself. It does not connect a subnet on desktops and routers. Windows, macOS and Linux have the virtual network mode. On Android, the app takes the phone's traffic through the system VPN service and gives it to the node's proxy (tun2proxy).
- By default, Mesh Town is a SOCKS5/HTTP proxy, not a system-wide tunnel (a path that carries all traffic of the computer). A program must use a proxy or connect to `127.0.0.1:<port>`. On Windows, macOS and Linux (not in Flatpak), the virtual network mode carries programs that cannot use a proxy.
- You choose the exit on the Home page, from tiles. Mesh Town groups the tiles by town. Traffic goes through one exit only, and Mesh Town does not count it. IPv6 works only through an exit.
- Some mobile operators block direct connections between nodes.

Full list: [docs/LIMITATIONS.md](docs/LIMITATIONS.md). Releases of the 0.3.x line are a working network node, not a
hardened product.

## Building

You need Rust 1.94 or newer. To rebuild the Mesh Town page, you also need Node.js 22.18.

```sh
cargo build --release --locked -p meshtown-<os>                                 # with the tray; <os> is macos, linux or windows. Add -p meshtown-window for the window
cargo build --release --locked --no-default-features --features net-hyper     # no tray, for servers
```

To get the window, also build `-p meshtown-window`, and put `meshtown-window` next to `meshtown`. Without it, the tray opens the browser.

`make` prints the project command list; `make check` runs the tests and `clippy` as in CI. Release packages, containers
and the macOS bundle: [docs/BUILDING.md](docs/BUILDING.md).

## Documentation

- [docs/USAGE.md](docs/USAGE.md) — running the node, the settings file, invites, several towns, proxy and exit, relay, the log.
- [docs/NODE-PAGE.md](docs/NODE-PAGE.md) — the Mesh Town page: tabs, signing in, access and password reset, the API and the demo node.
- [docs/PHONE-ACCESS.md](docs/PHONE-ACCESS.md) — an iPhone or another device without the Mesh Town app.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — modules, protocols, data flow.
- [docs/CONFIG-FILE.md](docs/CONFIG-FILE.md) — the settings file.
- [docs/WEB-API.md](docs/WEB-API.md), [docs/WEB-API-config.md](docs/WEB-API-config.md),
  [docs/WEB-API-members.md](docs/WEB-API-members.md), [docs/WEB-API-embedding.md](docs/WEB-API-embedding.md) — the Mesh Town page's HTTP API.
- [docs/INSTALL.md](docs/INSTALL.md), [docs/BUILDING.md](docs/BUILDING.md), [docs/LIMITATIONS.md](docs/LIMITATIONS.md).
- [CHANGELOG.md](CHANGELOG.md), [SECURITY.md](SECURITY.md), [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Credits and license

The DHT and transport come from [townjump](https://github.com/mesh-town/townjump), a Rust rewrite of
[Holesail](https://github.com/holesail/holesail). The word list in town keys is the EFF Large Wordlist for
Passphrases (CC BY 3.0 US; the words are embedded in compressed form without the dice numbers, see
`core/members/wordlist/NOTICE.md`). The page is built with [Vue](https://vuejs.org/). Full list: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

AGPL-3.0-only, see [LICENSE](LICENSE). Contributions are accepted under Apache-2.0, see [CONTRIBUTING.md](CONTRIBUTING.md).
