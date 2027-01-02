# Mesh Town on MikroTik RouterOS 7

A Mesh Town node can run as a container on a MikroTik router. The container holds the console node (`meshtown-cli`). The node gives your local network (LAN) the Mesh Town page and a SOCKS5/HTTP proxy. The proxy reaches the other members. This page lists every command from an empty router to a running node. The other systems are in [INSTALL.md](INSTALL.md).

All commands are RouterOS 7 console commands (WinBox terminal or SSH).

## Requirements

- **RouterOS 7.21 or newer.** The commands below use `mountlists=`, which replaced `mounts=` in 7.21. On an older 7.x
  version, write `mounts=` in the `/container/add` command.
- **You need a model with an ARM, ARM64 or x86 CPU** and the `container` package. MIPS models (mipsbe, mmips, smips) and PPC cannot run containers. The hEX Refresh (EN7562CT) runs only 32-bit ARMv5 images, so it cannot run Mesh Town.
- **About 30 MB of disk space** for the image and the node data. If you have an external USB drive or disk, use it. Small models have little internal flash memory (the router's built-in storage). A fast disk makes the unpacking quicker.
- **Memory.** The node needs memory for its network tables. After the start, check the memory use with `/container/print`. To limit the node's memory, set `memory-high=` on the container.
- **A DNS server** in `/ip/dns` (or `dns=` on the container). RouterOS 7.24 and newer do not start a container that has neither.

## Enable containers

The default device mode disables containers. To allow them, run:

```
/system/device-mode/update container=yes
```

Then confirm the change on the device within 5 minutes. To confirm, press the reset button (or the mode button), or switch the power off and on. On an x86 machine, switch the power off. A reboot from the console does not confirm the change. If you do not confirm the change, RouterOS cancels it. RouterOS allows 3 unconfirmed attempts one after the other. After that, only a power-off or a button press resets the counter.

If the `container` package is not installed, upload it from the "Extra packages" archive of your RouterOS version. Then reboot the router. Then check the package:

```
/system/package/print
```

## Network

The container gets its own virtual Ethernet port (`veth1`) in a separate bridge with its own subnet:

```
/interface/veth/add name=veth1 address=172.17.0.2/24 gateway=172.17.0.1
/interface/bridge/add name=containers
/ip/address/add address=172.17.0.1/24 interface=containers
/interface/bridge/port add bridge=containers interface=veth1
/ip/firewall/nat/add chain=srcnat action=masquerade src-address=172.17.0.0/24
```

The masquerade rule gives the node access to the internet through the router. The node opens only outgoing
connections to other members, so it needs no incoming port from the internet.

If your firewall drops forwarded traffic by default, allow traffic between your LAN and the `containers` subnet in the `forward` chain. Containers always go through `forward`, also when you attach them to the main bridge. Add the rules before the final drop rule:

```
/ip/firewall/filter/add chain=forward action=accept src-address=172.17.0.0/24 comment="containers out"
/ip/firewall/filter/add chain=forward action=accept dst-address=172.17.0.0/24 comment="containers in"
```

(Use `place-before=` to put them above your drop rule.)

## Storage

The node keeps its identity, the town key and the settings in `/data`. Give it a directory on a disk. Then the data stays when you remove the container and create it again. The source is a directory, not a file. Replace `disk1` with your disk's
name (`/disk/print`):

```
/container/mounts/add list=meshtown src=disk1/meshtown-data dst=/data
```

If the directory does not exist, RouterOS creates it. Do not delete it. If you delete it, the container starts as a new node. The settings file in it is secret. It holds the town key and the node secret.

## Install from the registry

```
/container/add remote-image=ghcr.io/mesh-town/meshtown:latest interface=veth1 root-dir=disk1/meshtown mountlists=meshtown dns=1.1.1.1 logging=yes start-on-boot=yes name=meshtown
```

- `root-dir` must not exist yet. Do not share it with another container. Put it on the disk too.
- `logging=yes` writes the node's output to the RouterOS log. The sign-in link appears there at the first start.
- `start-on-boot=yes` starts the node after a router reboot.
- `dns=` sets the container's DNS server. If `/ip/dns` has servers, remove `dns=`.
- There is an image for each architecture: `ghcr.io/mesh-town/meshtown:<version>-arm64`, `<version>-arm` and `<version>-amd64`. The plain tag (`latest` or `<version>`) should give you the right image. If RouterOS writes "architecture mismatch" (7.25) or "exec format", the image is for another processor. Use the tag of your architecture (`/system/resource/print`, field `architecture-name`).
- If you see a certificate error while pulling, check the router clock first. If the clock is correct and the error stays, set `check-certificate=no`. This stops the certificate check for this container. Use it only if nothing else helps.

Wait until `/container/print` shows that the container is stopped. This means that RouterOS unpacked the image. Older versions show `status=stopped`. RouterOS 7.25 shows the state as a letter before the name. Then start the container:

```
/container/start meshtown
```

## Install from a file

When the router cannot reach the registry, load a tar for your architecture instead. The release has one file per
architecture, `meshtown-container-<version>-arm64.tar`, `-arm.tar` and `-amd64.tar`, and
`meshtown-container-<version>.sha256sums` with their checksums. On a computer, download the files from the [GitHub Releases](https://github.com/mesh-town/meshtown-dist/releases) page. Check the checksum (`shasum -a 256 -c meshtown-container-<version>.sha256sums --ignore-missing`). Then put the tar (an image archive) on the router's disk. For this, use WinBox "Files", `scp`, or `/tool/fetch` from a server that you control. Then run:

```
/container/add file=disk1/meshtown-container-<version>-arm64.tar interface=veth1 root-dir=disk1/meshtown mountlists=meshtown dns=1.1.1.1 logging=yes start-on-boot=yes name=meshtown
/container/start meshtown
```

## First start

The node prints a sign-in link to its output. Find it in the RouterOS log:

```
/log print where topics~"container"
```

The log shows two addresses. Open the one that starts with `http://172.17.0.2:7777/?token=`, in a browser on a computer in your LAN. Do not change the link. The address `127.0.0.1` works only inside the container. The token works once and expires after 10 minutes. If the token does not work, restart the container (`/container/stop meshtown`, then `/container/start meshtown`). The node prints a new link. When the container runs, `/container/print` shows the letter `R` before its name. To join a town, click "Join with an invite" on the page. Then paste the invite into "Invite you received". To create a town, click "Create a new town".

## Page and proxy

**The page** is at `http://172.17.0.2:7777`, and only at this address. Computers on your LAN reach this address through the router, which has the `containers` subnet. Do not forward the page to the router's own address with a `dst-nat` rule. The node checks the address that the browser used to open the page. It refuses any other address with a "403" error. This check protects the page from malicious websites. You cannot switch it off.

**The proxy** is at `172.17.0.2:1080`, also only at this address. If a computer has no route to the `containers` subnet, forward the port to the router's LAN address. Replace `192.168.88.1` with the router's LAN address:

```
/ip/firewall/nat/add chain=dstnat action=dst-nat protocol=tcp dst-address=192.168.88.1 dst-port=1080 to-addresses=172.17.0.2 to-ports=1080
```

The image starts the node with `--socks-access localnet`, which lets computers on your LAN use the proxy. If you
set your own `cmd=` on the container, repeat the flag: `cmd="run --socks-access localnet"`.

Programs that use the proxy (a browser setting, `socks5h://172.17.0.2:1080`) reach the other members by their names,
as described in [USAGE.md](USAGE.md). Do not open the proxy to the internet: forward port 1080 only for LAN
addresses.

Nothing else needs forwarding. The node's UDP port is random, and the node uses it only for outgoing connections. So you need no UDP rule.

## Town key and invite

To join a town without the page, put the key or the invite in the container's environment:

```
/container/envs/add list=meshtown-env key=MESHTOWN_KEY value="<your town key>"
/container/set meshtown envlist=meshtown-env
```

`MESHTOWN_INVITE` works the same way for an invite. [USAGE.md](USAGE.md#the-town-key) describes the key forms. Anyone who can read the router configuration can see environment values. If you want to keep a key private, use the page.

## Update

From the registry, pull the image again and restart:

```
/container/stop meshtown
/container/repull meshtown
/container/start meshtown
```

(`repull` exists in RouterOS 7.20 and newer. If you change `remote-image` to a new tag, you get the same result.) If you made the container from a file, stop and remove the container. Then load the new tar and add the container again with the same command:

```
/container/stop meshtown
/container/remove meshtown
```

The directory from the "Storage" section stays, so the node keeps its identity and settings. The page shows a message when a newer version is available.

## Limitations

- The node runs inside a container as the console node. It has no tray icon. You do all work on the page.
- You can open the page only at its page address (see above). Do not make the page available on the internet.
- Memory and disk use depend on the model; slow flash storage makes the first unpacking slow.
- The image supports ARM64, 32-bit ARM (ARMv7) and x86_64. The 32-bit ARM image (`-arm`) exists only in releases that have the ARMv7 build. A model with a MIPS CPU cannot run containers. Instead, use a computer or another router in the same local network (for OpenWrt and Keenetic, see [INSTALL.md](INSTALL.md#routers)).
- General program limits: [LIMITATIONS.md](LIMITATIONS.md).
