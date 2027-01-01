# Security policy

## Supported versions

Only the latest released 0.3.x version receives security fixes.

## Reporting a vulnerability

Do not open a public issue for a security problem. Use GitHub private vulnerability reporting for this repository:
the "Security" tab, "Report a vulnerability". Include:

- a description;
- the affected version;
- steps to reproduce.

You should get an answer within a week. The fix and the disclosure date are agreed with the reporter.

## Scope notes

### Town key, invites and members

- The town key alone does not let a node in. Members refuse a node that is not on the member list. An admin adds a node
  to this list; an invite does that at once.
- A person who has the key can find the records of the town in the DHT (the public directory where nodes find each other)
  and read the node ids in them. This person can also write wrong records, and then nodes can need more time to find each
  other. A removed member still has the key. If this is a problem, create a new town.
- A member can use the ports that you share with it and, if your computer is an exit, your internet connection.
- When an admin removes a member, the other members close their connections with it. The key does not change. An unused
  invite still works, also for the removed member. So revoke the invites that this person can have.
- An invite works one time and for one day. Give it to the person yourself. An admin can revoke an unused invite. The node
  of another admin learns about this when it connects to the town. Until then, it can still let a newcomer in.
- If two admins have no connection with each other, each of them can let in one node with the same invite. Check the member
  list after a new member joins.
- Make a person an admin only if you trust that person. If you do not trust an admin, remove that admin on the computer of
  the town creator. The removal is then complete at once. [ARCHITECTURE.md](docs/ARCHITECTURE.md#town-administration) tells
  you what to do if another admin removes them.
- A town trusts its creator for as long as the town exists, even after the creator leaves. If you stop trusting the creator,
  create a new town.
- Do not put a key or an invite in a command line on a computer that other people use: they can see it in the process list.
  Use the Mesh Town page, or the variables `MESHTOWN_KEY` and `MESHTOWN_INVITE` with `meshtown run`.

### Files of the node

- The settings file (`config.json`) holds the town key and the node secret. Do not share or commit it. On macOS and Linux,
  the node creates it with mode `0600` in a folder with mode `0700`. If the standard settings folder is open to other users,
  the node closes it when it writes the settings. On Windows, the folder has the rights of your user profile.
- After you leave a town, its key and the node secret stay on the disk, in the folder `nets/left-…` next to `config.json`. To
  delete them, delete this folder.
- The Android app does not let the system copy its data to a cloud backup or to a new phone. On a new phone, join the town
  again.

### Mesh Town page

- The page uses plain HTTP. In the default `localnet` mode, devices in the local network can reach it, and the password, token
  and cookie travel unencrypted. On an untrusted network, use `meshtown access page localhost`.
- A page session works only from the IP address that opened it. All users of one computer have the same loopback address, so
  this rule does not separate them.
- The commands and the tray send the page token only after the node proves that it knows this token.
- Do not share the page port or the proxy port through `ports.published`. Such connections arrive from `127.0.0.1`. They
  bypass the access mode of the page, and the proxy gives them the rights of a program on your computer.

### Proxy and exit

- The proxy has no password. In the `localnet` mode, any device in the local network can use it. See
  [INSTALL.md](docs/INSTALL.md#other-devices-through-the-proxy).
- The exit refuses private, loopback, link-local, CGNAT and multicast addresses, the addresses of its own computer and the
  public IPv4 address that the node knows as its own. The sites and address ranges in `exit.internal_net` are the exception:
  they are open to every member.
- An exit sees which hosts a member connects to, and it can change traffic that is not encrypted, for example plain HTTP. Mesh
  Town is not an anonymity network.
- Every program and every user of your computer can use the local proxy and the ports that you opened on `127.0.0.1`. On
  Android, this is also true for an app that you excluded from Mesh Town.

### Services with system rights

- The virtual network mode installs a service that runs as root (on Windows, as SYSTEM). It serves only the users for whom an
  administrator allowed the installation. While a virtual network is on, only the user who turned it on and the system account
  can change its list of apps. The service does not protect the allowed users from each other.
  See [TUNNEL-MODE.md](docs/TUNNEL-MODE.md).
- The service `meshtown` of the Debian package runs as root with systemd restrictions: it writes only to `/etc/meshtown`,
  does not see home folders and has three capabilities. With your own settings folder, and in some containers, the package
  turns off the folder restrictions. See [INSTALL.md](docs/INSTALL.md#restrictions-of-the-service).

### Downloads

- `SHA256SUMS` shows that a download is complete and not damaged. The file is in the same place as the builds, so it does not
  prove who made them.
- The apt repository and the OpenWrt feed are signed. The Keenetic feed is not signed.
- macOS builds are signed ad hoc and are not notarized. Windows builds have no publisher signature.
- Every release APK has one signing certificate. Its SHA-256 digest is
  `a46792c056b29a1a276ac12b5ab6607f3869b4411b125a425ae640db51ee9625`. To see the digest of a file, run
  `apksigner verify --print-certs meshtown.apk`.

### Other projects

- Problems in the DHT and transport libraries should go to their projects ([townjump](https://github.com/mesh-town/townjump)
  for the Rust port, Holesail and HyperDHT upstream for protocol-level issues); this repository covers the Mesh Town
  node, page and packaging.
