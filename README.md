# Mesh Town

**Reach your devices from anywhere — no port forwarding, no central server, no accounts.**

**Website: [mesh-town.github.io](https://mesh-town.github.io/)** — what it does, how it works and how to install.

Mesh Town connects your computers, phones and routers into a town: a private group of computers. Only its members can reach
each other. From a café, a train or another country, you reach the services on your own devices: SSH to a home server, RDP to
the office computer, a NAS or the web panel of a router.

You need no public IP address, no router setup, no server to keep running and no account.

![The Members tab of Mesh Town. It shows the devices of a town and which of them are online.](docs/screenshots/members.png)

Mesh Town runs on:

- macOS, Windows and Linux;
- Android phones and tablets, Android TV and Google TV (one APK for all);
- OpenWrt, Keenetic and MikroTik routers.

An iPhone, an iPad or another device connects without the Mesh Town app, through the free Hiddify app: see
[Phone access](docs/PHONE-ACCESS.md).

**Download:** [Android (APK)](https://github.com/mesh-town/meshtown-dist/raw/main/android/meshtown.apk) ·
[Windows](https://github.com/mesh-town/meshtown-dist/raw/main/windows/meshtown-setup.exe) ·
[macOS](#install) · [Linux](#install) · [routers](#install)

**Contents:** [Who it is for](#who-it-is-for) · [Install](#install) · [Quick start](#quick-start) · [Why it fits](#why-it-fits) ·
[How it differs](#how-it-differs) · [Not for you if](#not-for-you-if) · [Several towns](#several-towns-who-sees-what) ·
[Exit node](#also-use-a-member-as-an-exit-node) · [Safety](#safety) · [Limitations](#limitations) · [Building](#building) ·
[Documentation](#documentation)

## Who it is for

- **Homelab owners** — a Raspberry Pi, a NAS or Home Assistant at home, behind a router that you can't or don't want to open to
  the internet. Keep them in a town of your own. Share a single port with the family in another town.
- **Self-hosters with friends** — a media library, a file share or a game server that a few friends use. Put the server and the
  friends in a separate town. Your other devices are not in it, so your friends cannot see them. Each friend runs Mesh Town too.
- **System administrators** — a few computers at a client's office or at your relatives' home, each behind its own router. Make
  one town for each client. You are an admin in each town, and the clients never see each other. You can remove a lost laptop
  from the town at any time.
- **Small teams** — a development database, an internal web tool or a build machine, shared with colleagues without a cloud
  service in the middle. A second admin keeps the town working while the creator is away.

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

Two builds exist, and they share the settings. Run only one of them at a time:

- `meshtown` is the app: a window and an icon next to the clock. In a terminal or on a server, run `meshtown run`: it starts
  without them.
- `meshtown-cli` has no window and no icon. To start it, run `meshtown-cli run`. Homebrew installs both builds. For Windows and
  Linux, `meshtown-cli` is a separate download: the Debian package and the install script do not have it. On routers its name is
  `meshtown`.

The macOS app and the Windows programs are not signed with a publisher certificate, so the system asks you to confirm the first
start. [docs/INSTALL.md](docs/INSTALL.md) explains this check, updates, builds without a window, router details, archives of
each version and checksums.

## Quick start

1. **Start Mesh Town.** [Install](#install) it and open the app, or run `meshtown`. While this computer is in no town, the window
   opens by itself. Later, click **Open Mesh Town…** in the menu of the icon. On a server, run `meshtown run`: it prints a
   sign-in link to the Mesh Town page. The page has the same tabs as the window. The Linux install script starts Mesh Town as a
   service: to get the link, run `meshtown open --print`.
2. **Join or create a town.** If a member gave you an invite, click **Join with an invite**. Otherwise, click **Create a new
   town**.
3. **Invite the next device or person.** On the **Home** tab, click **Invite a member** and send the invite. Each invite works
   once and is valid for a day. Only an admin can invite.
4. **Share a port.** Open **Towns** → **Shared ports** and click **Share port**. Choose who can open it: all members or only
   some of them. The port can belong to a program on this computer or to another device in your local network.
5. **Use a port of a member.** In the same tab, click **Open on this computer**. Any program can then use the port at
   `127.0.0.1`, for example an SSH client. The page shows the number.

To open a shared web panel by a link, set the browser to use the Mesh Town proxy: the setup on the **Home** tab shows how. The
panel is then at `http://<device-name>.meshtown`.

On a server, start Mesh Town in one terminal and type the other commands in a second one. If Mesh Town already runs as a service,
skip the first command. In the build without a window, type `meshtown-cli` instead of `meshtown`.

```sh
meshtown run                        # keeps running until Ctrl+C
meshtown join "<invite>"            # join a town, or create one: meshtown town create <name>
meshtown invite                     # admins only: prints an invite for the next device
```

Every command and option: [docs/USAGE.md](docs/USAGE.md). The settings: [docs/CONFIG-FILE.md](docs/CONFIG-FILE.md).

## Why it fits

- **No port forwarding, no NAT rules, no public IP address.** The devices find each other and connect directly. If a direct
  connection is not possible, another member of your town can forward the traffic. The traffic stays encrypted from end to end.
- **It keeps working when you change networks.** Mesh Town notices the change between Wi-Fi, mobile data and a hotel network,
  and reconnects to the other members.
- **No central server.** The devices find each other through a public DHT: a directory that many computers on the internet keep
  together. Your town does not depend on a server of ours or yours.
- **No accounts.** A town is a secret key and a member list that its admins sign. A new member joins with a single-use invite.
- **No root or administrator rights to run.** Mesh Town is an ordinary program with a local proxy. You need these rights only to
  install a system package or to turn on the virtual network.
- **You choose who sees what.** A device can be in several towns, for example "my devices", "family" and "the team". It exists
  only for the members of these towns. You share each port with all members or with the members you choose.
- **Apps that cannot use a proxy work too.** On Windows, macOS and Linux, the virtual network carries the apps you choose, or all
  apps, through Mesh Town. See [docs/TUNNEL-MODE.md](docs/TUNNEL-MODE.md).

## How it differs

| The usual way | What it takes | With Mesh Town |
|---|---|---|
| Port forwarding and dynamic DNS | A public IP address (not available behind a carrier's NAT), a rule on every router, the service open to the whole internet | Nothing to open: only members reach the port |
| Your own tunnel server | A computer with a public IP address, its keys and routing, the work to keep it up | No server: members connect to each other directly |
| A tunnel or relay service | An account with the provider, your traffic through its servers | No account, no provider in the middle |
| A mesh network with a coordination server | An account, or a coordination server of your own, that every device signs in to | The members keep the member list |

What you give up: Mesh Town connects single ports (TCP and UDP), not whole IP networks.

## Not for you if

- you need a route to a whole subnet. Mesh Town shares single ports of a computer or of a device in its local network;
- you want to use an iPhone or an iPad, but no node of your town has a public TCP port, and no router or computer with Mesh Town
  is on the same Wi-Fi;
- you want anonymity. The members of a town trust each other, and an exit sees which hosts you connect to through it.

## Several towns: who sees what

A computer can be in up to 8 towns at once. To add one, click **Join or create another town** on the **Towns** tab, or run
`meshtown town create <name>`. In each town the computer has a separate identity, name, member list and list of shared ports.
Members of one town learn nothing about your other towns: not the devices, not their names, not the ports.

- `home-lab`: the NAS, the home server and your laptop. Nobody else is in it.
- `family`: the same NAS, with one shared port — the photo library. The SSH port stays in `home-lab`.
- `friends`: the home server shares the media library on port 8096 and the port of the game server. The laptops of your friends
  are in `friends` only. They see the server and these two ports, but not the NAS and not SSH.
- `contractor`: your office PC and the contractor's laptop, with one shared port. When the job ends, an admin removes the laptop.
  The town key does not change, and your other towns never knew about the contractor.

The person who creates a town is its first admin. Only admins invite people, remove members, make other admins and delete the town
for everyone. Make a second admin soon. All towns of a computer use the same local proxy and the same exit.

## Also: use a member as an exit node

A member can let the others open sites through its internet connection. The sites then see the IP address of that member. Use this,
for example, to reach a service that accepts connections only from your office or home address.

1. On the **Home** tab, click a member under **Choose an exit**.
2. Set a browser or a program to use the proxy `127.0.0.1:1080` (SOCKS5 and HTTP on one port). The setup on the **Home** tab
   shows how to do this for one browser, for all apps, or with the virtual network.

To test it in a terminal, run `curl -x socks5h://127.0.0.1:1080 https://example.com/`.

By default, sites open directly while Mesh Town is stopped. To prevent this, choose **Never open sites directly** in the setup
(`socks.strict` in the settings file).

## Safety

- **Trust the members that you invite.** A member can use the ports that you share with it and, if your computer is an exit, your
  internet connection. An admin can remove a lost device, and the town key does not need to change.
- **A new computer is an exit by default.** Members of your town can then open sites through it, and the sites see your IP address.
  Phones are not exits by default. To turn this off, use the switch on the **Home** tab or start with `--no-exit`.
- **A town is a boundary.** For a device that only you use, make a town that nobody else is in.
- **Keep the town key and `config.json` private.** The key alone does not make a device a member, but it shows the records of the
  town in the DHT. Put the key in `MESHTOWN_KEY` or in the settings file, not in a command line.
- **The Mesh Town page is plain HTTP, without encryption.** By default, devices in your local network can open its sign-in window.
  On a network that you do not trust, run `meshtown access page localhost`. Never share the port of the page or of the proxy.

More in [SECURITY.md](SECURITY.md).

## Limitations

- Without the virtual network, a program must support a proxy or connect to `127.0.0.1:<port>`. The virtual network works on
  Windows, macOS and Linux with systemd, but not in Flatpak and not on routers.
- Traffic goes through one exit at a time. Mesh Town does not count traffic and does not limit its speed.
- IPv6 addresses open only through an exit that has IPv6.
- Some mobile operators block direct connections between devices. Such a phone needs another member that forwards its traffic.

Full list: [docs/LIMITATIONS.md](docs/LIMITATIONS.md). The 0.3.x releases are a working network node, not a hardened product.

## Building

You need Rust 1.94 or newer. To rebuild the Mesh Town page, you also need Node.js 22.18 or newer.

```sh
cargo build --release --locked -p meshtown-<os> -p meshtown-window            # the app and its window; <os> is macos, linux or windows
cargo build --release --locked --no-default-features --features net-hyper     # no window and no icon, for servers
```

Keep `meshtown-window` in the same folder as the app. Without it, the app opens the page in the browser.

`make` prints the list of project commands. `make check` runs the tests and `clippy`, as in CI. Release packages, containers and the
macOS bundle: [docs/BUILDING.md](docs/BUILDING.md).

## Help and bug reports

Did you find a bug, or do you have a question or an idea? [Open an issue](https://github.com/mesh-town/meshtown/issues/new/choose).

For a bug, add the summary of your node: on the Mesh Town page, open **Diagnostics** and click **Copy summary for help**. Then
paste the summary into the issue.

Issues are public. Read the summary before you post it: it can contain names of sites, members and towns. Do not post the town
key, an invite or the full log.

Report a security problem in private: see [SECURITY.md](SECURITY.md).

## Documentation

| Document | What is in it |
|---|---|
| [INSTALL.md](docs/INSTALL.md) | installation and updates on every system, checksums |
| [USAGE.md](docs/USAGE.md) | commands, invites, towns and members, shared ports, proxy and exit |
| [NODE-PAGE.md](docs/NODE-PAGE.md) | the Mesh Town page: tabs, sign-in, access, password reset |
| [TUNNEL-MODE.md](docs/TUNNEL-MODE.md) | the virtual network on Windows, macOS and Linux |
| [PHONE-ACCESS.md](docs/PHONE-ACCESS.md) | an iPhone or another device without the Mesh Town app |
| [MIKROTIK.md](docs/MIKROTIK.md) | a container on a MikroTik router |
| [CONFIG-FILE.md](docs/CONFIG-FILE.md) | every setting |
| [LIMITATIONS.md](docs/LIMITATIONS.md) | what Mesh Town does not do |
| [ARCHITECTURE.md](docs/ARCHITECTURE.md), [BUILDING.md](docs/BUILDING.md) | for developers: modules, protocols, builds |
| [WEB-API.md](docs/WEB-API.md) ([settings](docs/WEB-API-config.md), [members](docs/WEB-API-members.md), [state](docs/WEB-API-state.md), [embedding](docs/WEB-API-embedding.md)) | the HTTP API of the page |
| [CHANGELOG.md](CHANGELOG.md) | changes in each release |

## Credits and license

The DHT and transport come from [townjump](https://github.com/mesh-town/townjump), a Rust rewrite of
[Holesail](https://github.com/holesail/holesail). The word list in town keys is the EFF Large Wordlist for
Passphrases (CC BY 3.0 US; the words are embedded in compressed form without the dice numbers, see
`core/members/wordlist/NOTICE.md`). The page is built with [Vue](https://vuejs.org/). Full list: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

AGPL-3.0-only, see [LICENSE](LICENSE). Contributions are accepted under Apache-2.0, see [CONTRIBUTING.md](CONTRIBUTING.md).

Commercial license: meshtown.app@gmail.com
