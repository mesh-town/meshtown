# Installing Mesh Town

This page lists the builds for every supported system. It also explains how to update and what to check before you run a download. The short version is
in [README.md](../README.md#install).

## macOS

**Homebrew** (Apple silicon and Intel) is the easiest way:

```sh
brew install mesh-town/macos/meshtown
```

Then `meshtown` opens the tray app, and `meshtown` with arguments works as the command-line program. The formula also
installs `meshtown-cli`; `meshtown-cli run` runs the node in a terminal until Ctrl+C.

Homebrew 7 refuses formulas from a tap it does not trust yet; the full name above trusts the formula. If you prefer
`brew tap mesh-town/macos` first, run `brew trust mesh-town/macos` before `brew install meshtown`.

**Without Homebrew**, download [MeshTown-macos-arm64.zip](https://github.com/mesh-town/meshtown-dist/raw/main/macos/MeshTown-macos-arm64.zip)
(Apple silicon) or [MeshTown-macos-x86_64.zip](https://github.com/mesh-town/meshtown-dist/raw/main/macos/MeshTown-macos-x86_64.zip)
(Intel). The builds are not signed with a publisher certificate, and Apple has not notarized them (scanned them for
malware). Unzip the file and move `MeshTown.app` to Applications. Safari unzips the file by itself.

Gatekeeper, the macOS check of downloaded apps, blocks the first start of a zip that you downloaded in a browser. To allow it:

1. Open `MeshTown.app`. In the warning **"MeshTown" Not Opened**, click **Done**, not **Move to Trash**.
2. Open **System Settings → Privacy & Security**, scroll down and click **Open Anyway**.
3. In the next window, click **Open Anyway** again and enter the administrator password. Mesh Town starts.

Or remove the quarantine mark in a terminal, then open the app:

```sh
xattr -dr com.apple.quarantine /Applications/MeshTown.app
```

Homebrew does not set this mark, which is why no window appears there.

### Update on macOS

- **Homebrew:** run `brew upgrade meshtown`. Then click **Quit Mesh Town** in the menu of the menu bar icon and run `meshtown`
  again. Until then, the old version runs.
- **Zip:** click **Quit Mesh Town** first: macOS does not replace an app that is open. Download the zip again and replace
  `MeshTown.app` in Applications. Gatekeeper blocks the new version too, so do the steps above again.

### Remove from macOS

1. If **Start at login** is on, turn it off on the Settings tab of the Mesh Town page.
2. Click **Quit Mesh Town** in the menu of the menu bar icon. If you skip this step, Mesh Town continues to run.
3. If you turned on the [virtual network](TUNNEL-MODE.md), remove its service before you remove the app. macOS asks for the administrator password.
   - Homebrew: `meshtown tunnel-service uninstall`
   - Zip: `/Applications/MeshTown.app/Contents/MacOS/meshtown tunnel-service uninstall`
4. Remove the app. With Homebrew, run `brew uninstall meshtown`. Without Homebrew, move `MeshTown.app` to the Trash.
5. If you set the setup address (PAC) in macOS, turn it off: **System Settings → Network →** your network **→ Details… → Proxies →
   Automatic Proxy Configuration**.

The settings stay in `~/Library/Application Support/meshtown`. This folder holds the town key and the secret key of this computer. To delete
them too, delete the folder.

## Windows, Linux, Android

Download from [meshtown-dist](https://github.com/mesh-town/meshtown-dist); the files without a version in the name are
always the latest build.

| System | File |
|---|---|
| Windows, installer | [meshtown-setup.exe](https://github.com/mesh-town/meshtown-dist/raw/main/windows/meshtown-setup.exe). For a silent install, run `meshtown-setup.exe /S` |
| Windows, with the tray icon | [meshtown.exe](https://github.com/mesh-town/meshtown-dist/raw/main/windows/meshtown.exe) |
| Windows, console only | [meshtown-cli.exe](https://github.com/mesh-town/meshtown-dist/raw/main/windows/meshtown-cli.exe) |
| Linux, x86_64 | [meshtown-linux-x86_64.tar.gz](https://github.com/mesh-town/meshtown-dist/raw/main/linux/meshtown-linux-x86_64.tar.gz) |
| Linux, aarch64 | [meshtown-linux-aarch64.tar.gz](https://github.com/mesh-town/meshtown-dist/raw/main/linux/meshtown-linux-aarch64.tar.gz) |
| Android 8.0 or newer | [meshtown.apk](https://github.com/mesh-town/meshtown-dist/raw/main/android/meshtown.apk) |

On Android, the update banner links to the APK. Download it and open it again. The same APK works on 32-bit and 64-bit ARM phones, and on Android TV and Google TV.

On Debian and Ubuntu, use the apt package. It updates together with the other system packages ([Debian, Ubuntu (apt)](#debian-ubuntu-apt)).
Console-only Linux builds are `meshtown-cli-linux-x86_64.tar.gz` and `meshtown-cli-linux-aarch64.tar.gz` in the same
folder. To unpack, start, update and remove an archive, see [Linux archive](#linux-archive). Each system's folder also has `SHA256SUMS` and notes. Earlier versions are in
[GitHub Releases](https://github.com/mesh-town/meshtown-dist/releases).

The Windows binary has no publisher signature. On the first start, Windows SmartScreen (the Windows check of downloaded programs) may show a warning.

The Windows installer adds a Windows Firewall rule that allows incoming connections to the installed `meshtown.exe`. It also removes the rules that block this file: Windows can add such rules when it asks about network access. The uninstaller removes the rule of the installer.

Every system uses the same names. `meshtown` is the build with the tray icon. `meshtown-cli` is the console build: `meshtown-cli run` runs the node in a terminal until you press Ctrl+C. The Debian package, the install script and the `meshtown-linux-…` archives have `meshtown` but not `meshtown-cli`: there, run `meshtown run`. The two builds share settings, so do not run both at the same time.

## Linux node in the background, console only

On a Linux computer without a graphical session, run `meshtown-cli` as a systemd user service. Use the console
archive `meshtown-cli-linux-x86_64.tar.gz` or `meshtown-cli-linux-aarch64.tar.gz`; it has the virtual network mode. Unpack it and put `meshtown-cli` in `~/.local/bin`.
Create `~/.config/systemd/user/meshtown-cli.service`:

```ini
[Unit]
Description=Mesh Town node

[Service]
Type=simple
ExecStart=%h/.local/bin/meshtown-cli run
Environment=NO_COLOR=1
Restart=on-failure
RestartSec=5

[Install]
WantedBy=default.target
```

Then run:

```sh
systemctl --user daemon-reload
systemctl --user enable --now meshtown-cli.service
loginctl enable-linger "$USER"
```

The command `loginctl enable-linger` keeps the service running after you sign out and starts it at boot. Do not use
this unit together with the [install script](#linux-install-script): both run the same node and share the settings.

To turn on the virtual network mode, run `meshtown-cli vpn on` as your usual user, not through `sudo`. The first time, it installs the system service and asks for your
password through `sudo`. To turn it off, run `meshtown-cli vpn off`. See [TUNNEL-MODE.md](TUNNEL-MODE.md). To remove the system service,
run `sudo ~/.local/bin/meshtown-cli tunnel-service uninstall`. To remove the node service, run
`systemctl --user disable --now meshtown-cli.service` and delete the unit file.

## Linux install script

The script installs Mesh Town for one user on x86_64 or aarch64. It needs no root. It sets up a systemd user service. Run it:

```sh
curl -fsSL https://mesh-town.github.io/meshtown-dist/linux/install.sh | sh
```

To update, run the same command again. To remove Mesh Town, run:

```sh
curl -fsSL https://mesh-town.github.io/meshtown-dist/linux/install.sh | sh -s -- --uninstall
```

## Linux archive

Use the archive on a system without apt, or to run Mesh Town without an installation. Run:

```sh
curl -LO https://github.com/mesh-town/meshtown-dist/raw/main/linux/meshtown-linux-$(uname -m).tar.gz
tar -xzf meshtown-linux-$(uname -m).tar.gz
cd meshtown-[0-9]*/
./meshtown
```

The archive makes a folder with the version in its name. The last command starts the tray app. In a terminal or on a server,
run `./meshtown run` instead. Where the documents say `meshtown`, type `./meshtown` in that folder.

The console archive `meshtown-cli-linux-$(uname -m).tar.gz` makes a folder `meshtown-cli-…`. Start the node there with
`./meshtown-cli run`.

To update, click **Quit Mesh Town** in the menu of the icon, or press Ctrl+C in the terminal. Delete the old folder, then run
the commands again. The settings are in `~/.config/meshtown` and stay. To remove Mesh Town, quit it and delete its folder.

## Flatpak

If the computer has no `flatpak` command, install it first. On Debian and Ubuntu, run `sudo apt install flatpak`.
To install Mesh Town, run:

```sh
flatpak install --user https://mesh-town.github.io/meshtown-dist/linux/flatpak/io.github.mesh_town.MeshTown.flatpakref
```

Flatpak asks to add Flathub and to install the app: answer `y`. If the computer does not have the GNOME runtime yet, Flatpak
downloads it too. Together they take about 2.5 GB on the disk.

Start Mesh Town from the application menu, or run the command below. If the menu does not show it, sign out of the desktop and
sign in again. Where the documents say `meshtown`, type this command:

```sh
flatpak run io.github.mesh_town.MeshTown
```

To update, run `flatpak update`. If the app is open, click **Quit Mesh Town** in the menu of its icon and start it again. Until
then, the old version runs.

The settings are in `~/.var/app/io.github.mesh_town.MeshTown/config/meshtown/config.json`. To remove Mesh Town, quit it and run
the command below. The settings stay. To delete them too, add `--delete-data`:

```sh
flatpak uninstall --user io.github.mesh_town.MeshTown
```

The Flatpak build has no virtual network mode ([TUNNEL-MODE.md](TUNNEL-MODE.md)).

## Debian, Ubuntu (apt)

The package `meshtown` (amd64 and arm64) comes from a signed apt repository,
`https://mesh-town.github.io/meshtown-dist/linux/debian`. Download the `.deb` once; it adds the repository and its key:

```sh
wget https://mesh-town.github.io/meshtown-dist/linux/debian/meshtown_amd64.deb   # or meshtown_arm64.deb
sudo apt install ./meshtown_amd64.deb
```

To update later, run `sudo apt update && sudo apt upgrade`. The package installs the service `meshtown` but leaves it
stopped. Settings are in `/etc/meshtown/config.json`.

To join an existing town, get a single-use invite from a member. Open a root shell with `sudo -i` and run this command once. The
variable keeps the invite out of the process list, where other users can see it:

```sh
MESHTOWN_INVITE=mesh-invite2-… meshtown run --config /etc/meshtown/config.json
```

When the command reports that it joined, press Ctrl+C and close the root shell. Then run the node in the background:
`sudo systemctl enable --now meshtown`. If this is a desktop with the tray, do not enable the service. Two nodes on one computer try to use the same ports.

`sudo apt remove meshtown` (or `apt purge`) removes the package; `/etc/meshtown/` with the town key stays.
The package owns `/etc/apt/sources.list.d/meshtown.sources`: a package update overwrites hand edits.

### Restrictions of the service

The service `meshtown` runs as root, but systemd restricts it. It writes only to `/etc/meshtown`, does not see home folders and
has only the system rights that a node needs. To change a restriction, run `sudo systemctl edit meshtown`, add lines below
`[Service]` and restart the service. Examples:

- **Another command.** Write an empty line `ExecStart=` first, then the line with your command.
- **Settings in another folder.** Add `ReadWritePaths=<folder>`. For a folder in `/home` or `/root`, also add
  `ProtectHome=no`. The next update of the package finds this folder in your command and turns off the folder restrictions.
- **An `ExecStartPost=` command with `nft` or `iptables`.** It fails, because the service has no `CAP_NET_ADMIN`. Put such
  commands in a separate service.

Some containers, for example LXC without `nesting`, do not let systemd restrict folders. There the package turns off the folder
restrictions when you install it, and `apt` prints a line about this.

If you install `systemd-resolved` while the node runs, restart the service: `sudo systemctl restart meshtown`. Before that, the
node cannot look up names.

## Routers

- **OpenWrt** (24.10 with `opkg` and 25.12 with `apk`). On the router, as root:

  ```sh
  wget -O- https://mesh-town.github.io/meshtown-openwrt/install.sh | sh
  ```

  The script detects the router's package manager, adds the signed package feed and installs the package
  `meshtown`. The service starts when the router boots. The script supports 64-bit ARM, 32-bit ARM Cortex, x86_64 and MIPS 24Kc or
  74Kc (MIPS32 release 2). It does not support ARMv5/v6, 32-bit x86 or MIPS32 release 1 routers. The
  [architecture table](../platforms/linux/build/openwrt/README.md#supported-architectures) lists every name.

  To update, run only the command for your OpenWrt version. To see the version, run `grep DISTRIB_RELEASE /etc/openwrt_release`.

  - OpenWrt 24.10 (`opkg`): `opkg update && opkg upgrade meshtown`
  - OpenWrt 25.12 (`apk`): `apk update && apk upgrade meshtown`

  To join a town, ask a member for a single-use invite. Then run these commands once:

  ```sh
  /etc/init.d/meshtown stop
  MESHTOWN_INVITE=mesh-invite2-… meshtown run --config /etc/meshtown/config.json
  ```

  When the command reports that it joined, press Ctrl+C. Then start the service. The node saves the town in the settings file.

  Manual installation and details: [platforms/linux/build/openwrt/README.md](../platforms/linux/build/openwrt/README.md).

- **Keenetic** (router with Entware installed; MIPS and aarch64 models). Over SSH on the router:

  ```sh
  wget -O- https://mesh-town.github.io/meshtown-keenetic/install.sh | sh
  ```

  The script reads the Entware architecture, adds the package feed and installs the package `meshtown`; the service
  `/opt/etc/init.d/S99meshtown` starts on boot. This feed is not signed. To update, run `opkg update && opkg upgrade meshtown`. We have not tested this on a live
  KeeneticOS router yet.

  To join a town, ask a member for a single-use invite. Then run these commands once:

  ```sh
  /opt/etc/init.d/S99meshtown stop
  MESHTOWN_INVITE=mesh-invite2-… meshtown run --config /opt/etc/meshtown/config.json
  ```

  When the command reports that it joined, press Ctrl+C. Then start the service. The node saves the town in the settings file.

- **MikroTik** (RouterOS 7.21 or newer, ARM, ARM64 or x86 model with the `container` package). The node runs as a
  container from the image `ghcr.io/mesh-town/meshtown`; the commands for the town, the storage and the first start
  are in [MIKROTIK.md](MIKROTIK.md). MIPS models cannot run containers.

## Joining a town

On a desktop, click **Join with an invite** on the Mesh Town page. Then paste the invite. In a terminal, run:

```sh
MESHTOWN_INVITE=mesh-invite2-… meshtown run
```

The variable keeps the invite out of the process list. In the Windows command prompt, run
`meshtown run --invite mesh-invite2-…`.

You can also join with a town key: run `meshtown join <key>`. [USAGE.md](USAGE.md) describes both ways. Servers and routers join with
`--config`, as their sections above describe.

## Other devices through the proxy

Phones, tablets and other computers can reach the town through a node's proxy. Enter its setup address (PAC) in their Wi-Fi or network settings:

- On the desktop that runs the node: `http://127.0.0.1:1080/proxy.pac`.
- On a router: `http://<router IP address>:1080/proxy.pac`, for example `http://192.168.1.1:1080/proxy.pac`. Before that, open the
  proxy for the home network. Set `"socks": {"access": "localnet"}` in the settings file. Then restart the service.

In the setup address, use the IP address, not a name such as `router.lan`: the node refuses the PAC under any name except `localhost`.

The proxy has no password. Any device on the home network can use it. If the guest Wi-Fi is not separate from the home network, guest devices can use it too. Do
not open port 1080 on the WAN side (the router's internet side).

Through the proxy, a device can open only one address of the computer that runs the node: the address that the device uses for the
proxy. `localhost` and the other addresses of this computer are closed. All ports on the open address are available through the
proxy, also a port that the firewall of this computer closes for the home network.

The proxy works only on the home network. To connect a phone on mobile data without the Mesh Town app, see [PHONE-ACCESS.md](PHONE-ACCESS.md).

## Release archives

[GitHub Releases](https://github.com/mesh-town/meshtown-dist/releases) holds these versioned archives: macOS (`MeshTown.app`
in `MeshTown-macos-arm64-<version>.zip` and `MeshTown-macos-x86_64-<version>.zip`), Linux (x86_64 and aarch64, static
builds, `.tar.gz`), Windows (x86_64, `.zip` and the installer `meshtown-setup-<version>.exe`), console-only builds for 32-bit ARM and MIPS Linux. It also holds
`SHA256SUMS`. Every platform has a `meshtown-cli-…` archive without the tray; the other archives are the tray builds.
The Linux x86_64 and aarch64 targets also have `meshtown-router-…` archives. They hold the console build without the virtual
network mode, for routers and the container image. Among the console builds, only the `meshtown-cli-…` archives of these
two targets have the virtual network mode.
Before you run an archive, check it against `SHA256SUMS` (`shasum -a 256 -c SHA256SUMS --ignore-missing`). This finds a damaged
download. It does not prove who made the archive, because `SHA256SUMS` is in the same place and has no signature.

The Mesh Town page tells you when a newer version is out.
