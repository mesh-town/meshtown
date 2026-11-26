# Mesh Town usage reference

This is the reference for running a node: command-line options, the settings file, joining a network, the proxy and
exit, site checks, the node page and the log. For a short introduction see [README.md](../README.md).

## Running the node

Without a subcommand `meshtown` picks one itself: `tray` in the desktop build, `run` in a build
without it (`--no-default-features --features net-hyper`). An explicit subcommand is never changed.

The command is named the same on every system: `meshtown` is the build with the tray, `meshtown-cli` is the build
without it (the node runs in the terminal until Ctrl+C). The examples below use `meshtown`; in the build without the
tray type `meshtown-cli` instead, for example `meshtown-cli run …`. The hints the program prints name the command the
way it was started.

```sh
meshtown network create our gaming room   # new network on the running node; this node is its admin (a second one goes to a new slot)
meshtown network create --key-only [--raw] [LABEL]...   # only print a key, no running node: the settings file gives the admin
meshtown network list                 # this computer's networks (--json for the node's reply)
meshtown network key [--raw]          # the network key (--raw: the machine form mesh2-… of the same network)
meshtown network inspect "<key or invite>"   # what a key or an invite is, without joining
meshtown network delete --yes [--net NETWORK]   # delete the network for everyone (admins only)
meshtown member list                  # the network members; admit, exclude, unexclude, block, unblock, admin: see Members
meshtown join "<invite or key>" [--timeout SECONDS]   # join a network on the running node, or write it into the settings file
meshtown access ifaces NAME... [--if-unset]  # which networks the node accepts connections from (see below)
MESHTOWN_KEY="<key from network create --key-only or from an admin>" \
  meshtown run [--key KEY] [--invite TEXT] [--config PATH] [--no-config] [--set PATH=VALUE]... [--site SITE]... \
  [--socks-port N] [--socks-access localhost|localnet] [--socks] [--no-socks] [--exit] [--no-exit] \
  [--block-site SITE]... [--web-port N]
```

### Joining from the terminal

`meshtown join "<invite or key>"` joins a network without opening the page. It finds a running node on the page port
(`--web-port`, otherwise `web.port` of the settings file, otherwise 7777) and asks it to join; with an invite it waits
up to `--timeout` seconds (1 to 3600, default 120) for a member to answer. The network label is printed on
stdout; progress and hints go to stderr. If this computer is already in another network, the new one is added as a
separate network; if it is already in this one, the command says so and changes nothing.

When no node answers on the port, `join` writes the network into the settings file itself: a key at once, an invite
after a member answers (the same time limit). It holds the page port while it works, so a node started at that moment
reports the port busy instead of running beside it; if the port is busy, run `join` again in a minute. Start the node
afterwards with `meshtown run`, the service or the icon. A settings file that cannot be read is left untouched and the
command fails. Exit codes: 0 joined (or already in the network), 1 refused, expired or timed out, 2 wrong usage.

### The network key

`--key` or `MESHTOWN_KEY` accepts a key of the form `label--word-word-group-<creator>` or a machine key `mesh2-…`. An older-format key (`mesh1-…`, or three words with a group) is no longer accepted; ask a network admin for a new invite. If neither
is given, the node reads the `network.key` field of the [settings file](#settings-file). If there is no key there
either, `--no-config` makes this an error right away; otherwise the node starts anyway and waits for you to join a
network from the page (see [First run without a key](#first-run-without-a-key)).

The key is split at the first `--`: the left part is the label, the right part is the random part, which is two words
from the EFF list plus a group of 21 characters (digits and letters, except `i`, `l`, `o`, `u`).

- **The label does not affect the key.** It is a caption for telling your networks apart, so a typo in the label does
  not lead to another network. A label without a random part is an error; a random part without a label is fine.
- In the random part, case, spaces instead of hyphens and underscores do not matter, and the letters `o`, `i` and `l`
  are read as the digits `0` and `1`. A key copied from a screen with a mixed-up letter still opens the same network.
- A word that is not in the list is an error that names the word; this is how a typo made while copying is caught.
- The random part has 130.8 bits of strength (two words, 25.8 bits, plus 21 characters, 105 bits). The key is
  derived instantly: a fast hash, no Argon2id and no large memory peak.
- Prefer `MESHTOWN_KEY` or the settings file over `--key`: an argument is visible in the process list.

## Tray

In a build with the tray (the macOS `.app` and the `gui` builds for Linux and Windows) `meshtown` without a subcommand
starts the tray icon (the `meshtown-cli` build has no tray: `meshtown-cli run …` keeps the node in the terminal). The tray runs the node and opens the node page from its menu. On macOS and Windows the node's
log goes to `meshtown.log` and the tray's to `meshtown-tray.log` in the settings directory; Linux does not write
these files. For the macOS package itself see [platforms/macos/build/README.md](../platforms/macos/build/README.md).

## Start at login

The "Start at login" switch on the Settings page of the node page makes the tray start when you sign in. It is
available in the tray builds (the macOS `.app`, the `gui` builds for Linux and Windows). Saving the switch creates
or removes a per-user entry, which you can also remove by hand:

- macOS: `~/Library/LaunchAgents/<label>.plist` (a LaunchAgent);
- Linux: `~/.config/autostart/meshtown.desktop` (or under `$XDG_CONFIG_HOME`);
- Windows: the value `Mesh Town` under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`.

If you switch the entry off in the system settings, the page shows the switch as off. On Windows a console window may
flash briefly at sign-in.

## Settings file

The node settings live in `config.json`: the network key, the node secret (the permanent node ID is derived from it) and the run parameters. Each field is taken in the order "default → file → flag", **per field, not per
file**: `--socks-port 1081` changes only the SOCKS5 port and everything else comes from the file. A flag applies to
one run and does not change the file.

Where the file is looked for (the first rule that applies wins):

1. `--config PATH`, as given;
2. the `MESHTOWN_CONFIG` variable, as given (the flag is stronger than the variable);
3. `config.json` next to the program, if it is there (portable mode: a flash drive, a directory on a router);
4. otherwise the standard place: Windows `%APPDATA%\meshtown\config.json`; macOS
   `~/Library/Application Support/meshtown/config.json`; Linux as root `/etc/meshtown/config.json` (`/opt/etc/meshtown/config.json` when the program is in `/opt/bin`, as with Entware); Linux as an
   ordinary user `$XDG_CONFIG_HOME/meshtown/config.json`, or `~/.config/meshtown/config.json` if that is unset.

What the flags and the subcommand do:

- First run with no file: the node creates it (in the standard place or at `--config`) with **defaults and a new node
  secret**, not with the flags you typed. Flags describe this run, not permanent settings. A restart takes the secret
  from the file, so the node identifier stays the same.
- `--set <path>=<value>` (repeatable) sets any stored field for this run only, such as `--set probe.interval_sec=20`;
  the value is JSON (`20`, `true`, `null`) or a plain string. The file is not changed. To store a value, run
  `meshtown config set <path> <value>`; `meshtown config get [<path>]` shows the values, from the running node or
  from the file. A `--key` of another network is added as a separate network (see the invite section).
- `--no-config` neither reads nor writes the file and works on defaults and flags. It cannot be combined with
  `--config`.
- `meshtown config path` prints the path to the settings file and runs nothing. At a normal start the path is also the
  first line of the log: `config: <path> (…)`.

The file is secret because it holds the network key and the node secret. The node creates it with mode `0600`, and the
directory it creates with `0700`. Field formats, writing and versions are described in
[CONFIG-FILE.md](CONFIG-FILE.md). Domain lists, cached member addresses and the shared network document are also stored
on disk next to the settings file.

## First run without a key

If the key comes from neither a flag, a variable nor the file, the node still starts as long as the node page comes
up. When the page is up the node prints the line `Mesh Town page: <address> — sign-in link…` (the address carries a
one-time token while no password is set), then two more lines, and waits:

    [node] You haven't joined a Mesh Town network yet. Open the Mesh Town page (its address is printed above) and click "Join with an invite" or "Create a new network".
    [node] Got an invite? In another terminal run: meshtown join "<invite>"

Join through the page with "Join with an invite" or "Create a new network" on the "Home" tab. The node then starts
for real, without restarting the process. The node never creates a network on its own: a key appears only through a
button on the page, `join` or `network create`.

With `--no-config` and no key it is an error right away, without waiting. It is also an error right away if the page
did not come up (for example, the `--web-port` port is busy) and there is no key.

## Node name and invite

**Node name.** Every node has a name that neighbors see in the log (`[member]`) and on the node page (the entry with
`self: true` in `peers[]` of `GET /api/state`). By default the name is two words from a built-in list, for example
`finch-unwary`. At the first run, when there is no settings file yet, the node picks them at random and writes them to
the file it creates. While the file stays in place, the name does not change. If the file is unavailable or unreadable
(`--no-config`, a corrupt file), the node derives the name from the key on every run and does not save it.

Set your own name with the `node.name` field of the settings file: up to 64 characters, non-Latin scripts are fine,
spaces at the edges are trimmed. An empty name entered on the page is replaced with a random one. A name with a control
character or a line break is not accepted: the node logs why and uses the default name for this run without touching
the file. Names are not unique, so two nodes may end up with the same one.

**Invite.** On a running node type `invite` in the console (or `invite <for whom>`, a caption for yourself of up to 64
characters). The node prints a `mesh-invite2-…` string several hundred characters long. It is **single-use and valid
for a day**. The string does not contain the network key. It holds a one-time secret, the network label and the
addresses of up to five members; the new node receives the key from a member once that member has verified the secret.
Whoever presents the string first joins; a second attempt is refused with "another node has already joined with
this invite".

An unused string stops being valid after a day and is removed from the shared network document (nodes clean up their
entries once an hour and at start). Hand the string over in person anyway.

The new node joins without waiting for a DHT lookup:

    meshtown run --invite mesh-invite2-…
    MESHTOWN_INVITE=mesh-invite2-… meshtown run      # the same; the string is not visible in the process list

- If none of the members named in the string is online, the node logs "waiting for network members" and keeps
  retrying, for up to a day. While it waits, the page and the tray are not up; join from the page if you need the
  interface at once.
- The node writes the received key to the settings file itself, on its own (only `network.key`
  changes), so after a restart it joins the network without an invite. With `--no-config` there is no file: the node
  warns that the key is not saved and **does not print it**. It works until a restart, and then you need a new invite.
- With `--key` of the same network the invite is not spent; with a key of another network it is an error.
- If the settings file already holds a key of another network, the invite is spent and the received key is saved as a
  separate network beside the main one (`nets/<id>/config.json` in the settings file folder). The main
  network, its key and its file stay as they were, and the node starts both. An invite of a network the node already
  has is not spent.
- The same goes for `--key` of another network without an invite: the network is added beside the main one and the
  file keeps its key. A key of a network that is already saved is used. One node holds up to 8 networks (see "Several networks on one node");
  past that the run is refused before it goes to the network, and the invite is not spent.
- A network added this way runs with the main network's launch flags, except `--key`.
  It starts with the sites of the main network's list and the ones typed with `--site`;
  an added network joined by an invite also remembers the peer addresses from the invite, so it finds them at start.
- The same join is available on the node page, in the "Invite from a network member" field. The answer comes at once,
  and "waiting for members" is shown under the field. The field accepts a key or an invite, told apart by the prefix.
- One confirmation from a network member admits a new node. Nodes of an older version wait for a second
  confirmation and refuse such a node with `not admitted` until they are updated.

Console command:

```
invite [for whom] — a new single-use invite string for this network (valid for a day)
```

On the page, the "Invite a member" button on "Home" puts the same string on the clipboard.

## Managed networks

A network is administered: admins decide who is in and who is out. Only an admin can invite a person,
remove a member, make another member an admin or delete the network. Everyone else sees the member list and
uses the network as usual.

The network creator is its first admin and the *root*. The root keeps the role for good and cannot be made a regular
member (excluding it or taking the role away is refused with `creator`).

Right after creation the creator is the only admin. The page advises making a second member an admin, so that the
network can still be managed if the creator's computer is lost.

A key or an invite in the older format is refused with a message that it comes from an older version.

**Create.** On the page, "Add a network" (or "Join or create a network" when there is none) asks for a name and creates
the network. The tray menu has the item `Add a network…`, which opens the same form.

**Command line.** `meshtown network create <label>` creates a network on the running node and prints its key; when the
node already has one, the new network goes to a second slot (`--net <slot>` names a slot explicitly). `network create
--key-only` needs no node: it creates the settings file when there is none and prints a key whose first admin is
this computer; `--raw` prints the machine form. `network list` shows the slots, `network key` prints the saved key
(`--raw` for the machine form of the same network), `network inspect` explains a key or an invite, and `network delete
--yes` deletes a network for everyone.

**Invite.** Only an admin can issue an invite; for anyone else the button is replaced by
a note naming the admins, and the tray item is disabled. An invite that was not made by an admin is
refused when it is redeemed.

**Admins.** In the member list an admin opens a row's `⋯` menu and picks `Make admin` or
`Make regular member`. An admin can give up their own role (`Give up admin rights`) unless they are the only
one; the last admin cannot leave or give up the role, and is offered to make another member an admin
or to delete the network. Make a second admin soon.

**Remove.** An admin picks `Remove from network…` for a member. One admin's decision is enough. The removed node is disconnected from all members and needs a new invite to come back.
It sees which admin removed it.

**Delete for everyone.** `Delete network for everyone…` (the admin's own row) asks to type the network name.
All members leave the network, this computer too; it cannot be undone. A member that was offline leaves the network by
itself when it learns about it.

**What a regular member sees.** The network name, the line `Managed network · Admins: …`, the `Admin` badge on rows,
and a greyed `Remove from network (admins only)`. A member can still leave the network and block a node on this
computer. The HTTP shape of all this is in [WEB-API.md](WEB-API.md) (sections 1.3, 1.11 and, in [WEB-API-members.md](WEB-API-members.md), 1.12).

## Several networks on one node

A node can be in up to 8 networks at once. Use it to keep devices apart: a network for your own devices, one for
the family or friends, one per client or contractor. A member of one network learns nothing about another.

**Add a network.** On the page, "+" on the "Networks" tab: "Create" asks for a name, "Join" takes an invite. The
tray has `Add a network…`. In a terminal: `meshtown network create <label>` (this computer becomes its admin) or
`meshtown join "<invite>"`. Each added network lives in `nets/<id>/config.json` next to the main settings file and
starts with the main network's launch flags except `--key`. The phone app joins a second network the same way; it
does not share ports.

**Separate in each network:** the node's identity and name (set the name in the network's "Device settings"), the
member list and admins, invites, shared ports ("Shared services (ports)" concerns one network), whether this node
offers an exit to the network's members, and relay: a node relays only for members of the same network and uses
only them as relays.

**Shared by all networks:** the local proxy on `127.0.0.1:1080` and its exit choice (`proxy.net` names the network
whose exit list it uses), the node page and the tray. Through the proxy, `http://<device-name>.meshtown` finds
devices in every network this node is in, so a port a device shared with you in any of them opens the same way;
programs on your local network that use this proxy (`socks.access localnet`) see the same names. A local port
number can be opened only once across all networks. Open http://meshtown/ to check that the browser goes through
Mesh Town and to see the ports shared with you.

**Invite into the right network.** "Invite a member" and `invite` act on the network whose tab is open (`--net
<network>` in the terminal). An invite names its network, and a node that joins by an invite is admitted at once.
A node that joined with the network key instead waits as `pending` until a member confirms it on the page or with
`meshtown member admit <member>`.

**Leave or remove.** A member leaves one network without touching the others ("Device settings" → "Leave"). An
admin removes a member from one network only; the member keeps its other networks.

Example — a contractor and one server: create `contractor` on the office PC, invite the contractor's laptop,
publish port 8080 to "All members" of `contractor`. The laptop sees the office PC and that port, nothing from
`home-lab`. When the job ends, remove the laptop or delete `contractor` for everyone.

## Members

`meshtown member` works with a network's members on the running node, with the same list and actions as the page.

```sh
meshtown member list                          # who is in the network
meshtown member admit <member>                # let in a member who waits for admission
meshtown member exclude <member> [--reason TEXT]   # remove a member from the network for everyone
meshtown member unexclude <member>            # withdraw the removal
meshtown member block <member>                # refuse connections with a member, on this computer only
meshtown member unblock <member>
meshtown member admin <member> [--revoke]     # make a member an admin, or take the role away
```

`member list` prints one row per member; the name is the last column, so `awk '{print $1}'` gives the ids:

| Column | Meaning |
|---|---|
| `ID` | The first ten digits of the member's ID |
| `STATUS` | `member`, `pending` (waits for admission), `unlisted` or `excluded` |
| `ONLINE` | `yes` when the member is connected now |
| `ADMIN` | `yes` for an admin |
| `BLOCKED` | `yes` when this computer blocked the member |
| `NAME` | The node's name, or `-`; this computer's row ends with `(this computer)` |
| `REASON` | Only for an admin and for a removed computer: the reason an admin gave when removing the member, `(not given)` when there is none, `-` for everyone else |

The head is always printed. A summary and, for an admin, a hint about waiting members go to stderr. `--json`
prints the node's reply instead of the table.

**`<member>`** is a name (letter case is ignored) or the start of an id from `member list`, at least four hex digits.
A name wins over an id start. When several members match, nothing is done: the command lists the candidates and exits
with code 1, and you repeat it with a longer start of the id. An id that is not in the list is refused.

`admit`, `exclude`, `unexclude` and `admin` need the network's admin role. `block` and `unblock` don't:
a block is kept on this computer only. A refusal prints what the node said and what to do next, for example when you
pick your own computer or try to take the role from the only admin. Repeating an action that is already done
changes nothing and exits with code 0 (`Nothing changed: …`). `--reason` is up to 80 characters without control
characters; the removed member and admins see it, other members do not. On a computer an admin removed,
`status` prints `Excluded: <reason>` under the network line (`Excluded: no reason given` without one).
`--net <network>` picks the network when the computer has several. Exit codes: 0 done, 1 refused by the
node or no such member, 2 wrong command line, 3 no node running.

Admit the member who waits, on a node with its own settings file:

```sh
meshtown member list --config /etc/meshtown/config.json
meshtown member admit laptop --config /etc/meshtown/config.json
```

## When a direct connection fails (relay)

Nodes connect to each other directly, getting through their routers (NAT hole punching). When that does not
work — some mobile operators and a few routers prevent it — the node reaches the other member through a third
member of the same network, which relays the connection. Nothing has to be set up: relaying is on by default.

- **Who relays.** Any member of the network except one behind a NAT that gives every connection a different
  external port (a "random" NAT; some mobile operators do that). No public address is needed. A member starts
  relaying once it has learned its own NAT type, not immediately after start.
- **Who may use it.** Only members of the same network; your node relays only for them.
- **What the relaying member sees.** The traffic is encrypted end to end. The relaying member sees which members
  it connects, when and how much they send, not the content.
- **What the page shows.** In the member list and next to an exit, the path reads `direct` or
  `through another member`. The relayed side does not learn which member relays.
- **Turning it off.** `"net": { "relay": "off" }` in the settings file (see [CONFIG-FILE.md](CONFIG-FILE.md),
  section 8.3) stops both using and serving a relay; it takes effect after the node restarts (saved through the settings page or API, the field waits for a restart).
- **When it does not help.** If every member is behind a random NAT, a failed direct connection has no fallback.
  A relay without a public address is reached by its key through the DHT and can take a while to connect.
  See [LIMITATIONS.md](LIMITATIONS.md).

## Domain list

Every node has its own domain list. It is kept only on this node and is not passed to other members. The results of
site checks (with the site name) still reach all members; this is how the member columns on the "Site checks" tab
work.

Add a domain at start with `--site` (it can be repeated):

```sh
meshtown run --site example.com --site example.org
```

On a running node, commands are read from stdin, one per line:

```
domains add example.com
domains remove example.com
domains list
```

Domains are accepted only in ASCII form: a non-Latin domain is entered as `xn--…`. Adding and removing affect only
this node. With a settings file the list is kept on disk next to it and survives a restart; without one
(`--no-config`) it lives in memory and is lost on stop.

## Proxy and exit

The node runs a local proxy on `127.0.0.1:1080`: SOCKS5 and HTTP on one port, told apart by the first byte. Change the
port with `--socks-port`, turn the proxy off with `--no-socks`. The HTTP side understands `CONNECT host:port` and a
request with an absolute URI `http://…`; one HTTP connection serves one request. A browser or `curl` asks for a
domain, the node picks a path and moves the bytes:

```
curl -x socks5h://127.0.0.1:1080 https://example.com/
curl -x http://127.0.0.1:1080 https://example.com/
```

`socks5h` (with the `h`) is recommended: the node then resolves the name itself. Without it `curl` resolves the name
with the system resolver and hands the node a ready address. Either way the path is chosen by the same rule.

**Path choice.** The exit list is the settings field `route.exits`, an array of node IDs in priority order.

- If the list is empty, the node connects by itself.
- Otherwise the node tries the candidates in list order (never itself; only members that are online and work as an
  exit). It moves on to the next only if the stream to the chosen one did not open; any response code received from
  an exit is final.
- If no candidate fits, the program gets a refusal with code 4 ("host unreachable").

Edit the list through `PUT /api/config` (`config.route.exits`); it applies without a restart. The node page and the
tray change it the same way. There is no automatic choice by country or operator.

**Working as an exit.** Independently of its own `route.exits`, a node serves other members as an exit. It accepts a
request only from someone who has passed the handshake, and serves any domain on any port if the address is public.
Private, loopback, link-local, CGNAT and multicast addresses and the member's own address are refused (code 7).

Turn the exit off with `--no-exit`, with `exit off` in the console, or on the node page. The interface that exit
traffic leaves through is set only in the settings (`exit.interface`, see [CONFIG-FILE.md](CONFIG-FILE.md)).

`--socks-access` sets who can reach the proxy: `localhost` (this computer only, the default) or `localnet` (the
local network too); on a running node change it with `meshtown access proxy localhost|localnet`, which restarts the
proxy. `--set probe.full_cycle=true` is a testing option: it tests speed with 1 MiB to all members, not only the
chosen exit.

`meshtown access ifaces NAME...` sets which interfaces the node accepts connections from, for the proxy and the
page at once (`socks.ifaces` and `web.ifaces`). `NAME` is an interface name such as `br-lan`, the single word
`auto` (automatic) or `*` (no restriction). If the node is running, the command applies the change through
`PUT /api/config`; otherwise it writes the settings file (`--config PATH`; `--web-port N` names the running node's
page). With `--if-unset` it writes only when the file has neither field yet, which suits autostart scripts.

`meshtown access` with no action prints who can reach the page and the proxy and on which networks (`page localnet`,
`proxy localhost`, `ifaces auto`); `--json` prints the same four values in the shape of the `config` document.
`meshtown access page localhost|localnet` and `meshtown access proxy localhost|localnet` change the first two.

`--block-site SITE` (repeatable) only feeds the site checks (below): it makes the node treat the domain as blocked
without checking it. It does not affect the path choice.

Console commands:

```
socks              — what the SOCKS5 server listens on and whether the node works as an exit
route <domain>     — which path the node would pick now, without opening a connection
get <domain>       — request https://<domain>/ through its own SOCKS5
exit on | exit off — turn working as an exit on or off
```

## VPN mode

On Windows, besides the proxy, the node can send the traffic of the computer, or of the apps you choose, through
itself (the VPN switch, off by default; one UAC prompt installs the service, later starts need none). What it does,
how to turn it off and what Repair is: [TUNNEL-MODE.md](TUNNEL-MODE.md).

## Which mode to choose

The proxy modes are the default and need no administrator rights. The VPN mode exists on Windows only.

| Mode | When to use it | What it catches | What bypasses it | Administrator rights | When Mesh Town is stopped | When the chosen exit is unreachable |
|---|---|---|---|---|---|---|
| One browser (setup address or extension) | To try it out; leaves the system alone | The sites of that browser | Every other program | Not needed | Not strict: direct; strict: closed | Not strict: does not open, or direct; strict: closed |
| System proxy settings (setup address) | All browsers and programs that read the system proxy | Their TCP connections to sites | Programs without system proxy support (games, some messengers, the console, services), UDP, local addresses | Not needed | As above | As above |
| SOCKS5 set by hand | One program with its own proxy field | Only that program | Everything else | Not needed | Always closed; strictness does not apply | Closed |
| VPN (Windows only) | Programs that have no proxy setting | TCP on all ports, UDP and name lookups, of all programs or of those chosen by exe name | Programs not chosen | One Windows prompt at the first start; later the service runs by itself, also after a reboot | The VPN is removed and everything goes direct | Closed |

Limits of the VPN mode (details: [TUNNEL-MODE.md](TUNNEL-MODE.md)):

- It does not start while another VPN holds the default route.
- There is one VPN per computer, shared by all users, including after "Switch user".
- A changed list of apps takes effect at the next switch-on.
- Apps are matched by exe name.

Strictness: the setting "Keep sites closed when Mesh Town is off" (`socks.strict`, "Strict mode" in the wizard) acts
only on the setup file (PAC), that is, on the modes "one browser" and "system proxy settings". A hand-set SOCKS5
is always closed when Mesh Town is off; the VPN is removed on stop and everything goes direct. The setting itself:
[CONFIG-FILE.md](CONFIG-FILE.md).

## Site checks

The node checks every listed domain by itself and publishes the result to all members. A check goes in steps:
DNS (its own, over HTTPS), TCP, TLS with the real server name, HTTP. The result is one of these classes: `opens`,
`blocked: address spoofed`, `blocked by ISP`, `blocked for this country`, `blocked as a bot`, `site is down`.

Console commands:

```
check example.com
checks
```

The system resolver is not used. The DoH server address is given as a number (`checks.doh_server`, `1.1.1.1:443` by
default), and the domain address is taken from its answer. An address from the fake-IP pool (`198.18.0.0/15`) is
rejected by the check and no connection is opened.

`--set checks.provider_dns=192.168.1.1:53` adds a comparison with your provider's resolver: if the answers differ, the class is
`blocked: address spoofed`. The provider's answers are used for nothing else.

`--set checks.enabled=false` leaves only the domain list.

## Published ports

A member can publish a port of a program that runs on this computer and listens on `127.0.0.1`: a web page, an SSH
server, a file share. All members of the network, or only the members you select, see the port and can open it.
No one else sees it or can open it.

Everything is in the "Shared services (ports)" section of a network's tab on the "Networks" page, in two cards. It
concerns that network only.

In "My published ports" enter a port (1 to 65535), an optional name (up to 64 characters) and "Shared with": "All
members" or "Selected members", then press "Publish port".

- Each row shows a status: "responding", "not responding" (nothing listens on the port) or "not checked yet".
- "Edit" changes the name and the audience; "Unpublish" removes the publication.

"Ports shared with you" lists the ports other members of this network published to you.

- Click an address to open it in a browser set up to use Mesh Town; type addresses with `http://`.
- For other programs press "Open on this computer". The node starts a TCP listener on `127.0.0.1:<number>`, by
  default the member's port plus 2000 (80 becomes 2080); you can type another number. "Close" stops the listener.
- If the number is busy, the row says to choose another number.
- Browsers refuse some ports on principle; such a row is marked "not for the browser" and can only be used through
  "Open on this computer".

A port is TCP or UDP; choose the protocol when you publish. For a UDP port the node starts a UDP listener on
`127.0.0.1:<number>` instead, and the row has no browser address. A UDP publication's status is always "not
checked". If the publishing node is too old to serve UDP, the row says so after the first attempt.
A TCP and a UDP port of the same number are two separate publications. UDP port limits and behavior: [Limitations](LIMITATIONS.md).

The same data lives in the settings file, per network:

- `ports.published` is a list of `{port, proto, name, for}`, where `for` is `"all"` or a list of full node ids;
- `ports.opened` is a list of `{node, port, proto, local}`;
- `proto` is `"tcp"` (the default when absent) or `"udp"`;
- both lists hold up to 64 entries; `(proto, port)` is unique in `ports.published`, `(proto, local)` is unique in
  `ports.opened` and across all the node's networks (see "Several networks on one node").

Opening a `local` port that another network of the node already uses is refused with 422 and the text
`local port L is already opened in network "<name>"` (`local UDP port L …` for UDP). Example: publish a DNS server
listening on `127.0.0.1:53`, and open it on another member as `127.0.0.1:2053`:

```json
"ports": {
  "published": [ { "port": 53, "proto": "udp", "name": "dns", "for": "all" } ],
  "opened":    [ { "node": "<full node id>", "port": 53, "proto": "udp", "local": 2053 } ]
}
```

On the other member, `dig @127.0.0.1 -p 2053 example.com` then goes through the network. See [CONFIG-FILE.md](CONFIG-FILE.md) and
[WEB-API-config.md](WEB-API-config.md). There are no command-line flags for ports: use the page or the settings file.

## Node page

The node page has a "Home" tab with the essentials (state, joining a network, exit choice, proxy hint, node name,
permission to be an exit for other members) and five more tabs: "Networks", "Site checks",
"Diagnostics", "Log" and "Settings". The address changes by hash (`#peers`, `#settings`, and so on); on a narrow screen
the tabs become a horizontal strip.

The "Networks" tab has one tab per network and "+" to add a network (see "Several networks on one node"). A network's tab has three sections:

- "Members": the member list, invitations and requests;
- "Shared services (ports)": publishing and opening ports, see [Published ports](#published-ports);
- "Device settings": your name in this network, offering an exit to its members, leaving or deleting the network.

The address is `#peers/<network>/<section>` (`members`, `services`, `device`; without the last part, Members opens).
The old `#ports` address opens the main network's Shared services. The mobile app shows only "Members" and
"Device settings".

The page is a Vue application. Its sources are in `core/web_gui/ui/vue`; the built result is one file,
`core/web_gui/ui/bundle/app.js`, committed to the repository (rebuilt by `make web-build`, checked by
`make web-bundle-check`), so `cargo build` does not need Node.

The listener is built into the binary (`core/web_gui/mod.rs`, HTTP/1.1 on axum) and starts with the node. The port is
`--web-port N` (default 7777, the settings field `web.port`). To turn the page off, set `web.enabled: false` in the
file; there is no flag for this.

The node keeps a permanent access token in the `web-token` file next to the settings file (the tray and scripts read
it), but does not print it; at start it prints a link with a temporary token instead.

### Signing in, access and password reset

- **Open the page.** `meshtown open [--print] [--config PATH] [--web-port N]` asks the running node for a sign-in link,
  starts the browser on it and prints the addresses. Without a password the link carries a one-time token (10 minutes);
  with a password the address is plain. The browser is not started as root, in an SSH session, or on Linux without a
  display, and with `--print`; the link is only printed then. As a service, run it with `sudo` so it can read `web-token`.
  The command does not change the password or end sessions. Standard output holds the addresses only, one per line; the
  notes (that the browser was not started, how long the link lives) go to standard error. If nothing answers on the page
  port, the command exits with code 3; `--web-port N` points it at another port.

- **First sign-in.** While no password is set, the node prints an address with a temporary token at every start. The
  token is single-use and lives 10 minutes, for example `http://127.0.0.1:7777/?token=…` (in `localnet` mode there are
  two addresses: this computer and the one in the local network). Open it, and the page exchanges the token for a
  session and asks you to set a password (8 characters or more) and choose the access mode. A second attempt with the
  same link fails (the API answers `bad_token`); after that you sign in with the password. The tray opens the page with
  the permanent token and needs no password. The address with the temporary token also lands in the system log of a
  service (`journalctl`, `logread`): whoever can read it in the first 10 minutes can set the password before the
  owner. On a shared machine, set the password at once.
- **Access** (`web.access`) decides who can open the page. `localhost` means only this computer; `localnet` (the
  default) also admits local network devices (private addresses `10/8`, `172.16/12`, `192.168/16`,
  `169.254/16`). This is only about access to the node settings, not to the Mesh Town network or its traffic. Change
  it on the page or with `meshtown access page localhost|localnet [--config PATH] [--web-port N]`. Narrowing applies at
  once, widening after a restart.
- **Forgot the password.** `meshtown password reset [--config PATH] [--web-port N]` deletes the `web-password` file,
  ends all sessions and invalidates all earlier temporary tokens, then prints an address with a new temporary token
  (valid 10 minutes, once). On a stopped node it just deletes the file, and the address appears at the next start. On
  a running node the command talks to it with the permanent token from `web-token` next to the settings file.
  The address is the only thing on standard output; the confirmation goes to standard error.
- **Brute-force protection.** Five wrong passwords or tokens in a row from one address cause a one-minute block, and
  each further failure doubles it, up to 15 minutes. A session lives 7 days, and a node restart signs everyone out.
- **Limits.** The page is served over HTTP without TLS: on a local network the password, token and cookie travel in
  clear text, so on an untrusted network keep `localhost`. A known limitation: a page port published to the network
  through `ports.published` reaches the page from `127.0.0.1` and bypasses the access mode, so do not publish the page
  port. On a router, `localnet` relies on the WAN firewall (see [platforms/linux/build/openwrt/README.md](../platforms/linux/build/openwrt/README.md)).

### API and demo node

The HTTP API contract is [WEB-API.md](WEB-API.md): addresses, formats, error codes. The config schema is section 2 of
[WEB-API-config.md](WEB-API-config.md), and [WEB-API-embedding.md](WEB-API-embedding.md) (section 3.1) describes where
the listener lives inside the program. The page, the demo node and the built-in listener must match it exactly.

The demo node (`core/examples/web_demo/`) is a light way to try the page without starting a real node:

    make web-demo
    # http://127.0.0.1:7777/?token=dev

The full browser battery (Playwright, including an invite, joining with it and the foreign peer's "exit" flag in
the node table):

    make web-check                            # all cases
    make web-check ONLY=10-identity           # one case (several: ONLY="1 10-identity")

## Reading the output

Every line is `+<seconds>s [tag] text`. The tags:

| Tag | What it is about |
|---|---|
| `[node]` | version, network, what the node listens on, start and stop, the node name and identity (persistent, from the settings file, or temporary, with the reason on a separate line), joining by an invite |
| `[web]` | the node page: sign-in addresses (with a temporary token while no password is set), problems with the password file or a temporary token; the permanent token never appears here |
| `[config]` | the settings file: where it was taken from, what is in it, which fields were rejected, what flags override |
| `[invite]` | invites: joining progress ("waiting for network members", the pause between rounds), a refusal with a reason, writing the key to the settings file, addresses from an invite; the invite string itself on the `invite` command |
| `[net]` | the network choice report when it differs from the default (transport, discovery, sync) |
| `[hyper]` | the transport layer: connection closes with a reason, the network-change watcher (network lost or changed, sessions closed and resumed) |
| `[hyperdht]` | discovery on the DHT: records read from it and the number of members found |
| `[cache]` | the saved lists on disk: the address cache and member names (read and write problems), and removal of members not seen for a long time |
| `[auth]` | the handshake with a neighbor by the network secret: success or refusal |
| `[member]` | a verified member appearing or disappearing, with the short id, the neighbor's name in quotes if it sent one, and the member count |
| `[path]` | the chosen connection path to a member and the round-trip time |
| `[gossip]` | the group channel between members: inviting neighbors to it, re-invites |
| `[probe]` | the speed probe to a member: size, path, outcome |
| `[docs]` | the shared network document (checks, exit flag, country, program version): syncing with members, writing the node's own name |
| `[geo]` | detecting the node's own country (postponed when there is no network, or failed) |
| `[domains]` | local list edits (the `--site` flag, console) and the output of `domains list` |
| `[check]` | the result of checking one domain, the node's own or a neighbor's; `check` command errors |
| `[checks]` | a summary of checks, the schedule state, problems reading the domain list or results |
| `[console]` | errors parsing stdin commands; stdin closed (commands unavailable) |
| `[socks]` | the SOCKS5 server: listen address, connection errors, and each served request's result (path, outcome, bytes both ways, time) |
| `[http]` | the proxy's HTTP side (and the PAC file it serves): request results and rejected requests |
| `[route]` | the chosen path for a domain: itself, a member, or a refusal with a reason |
| `[exit]` | working as an exit: whose requests were accepted and how they ended |
| `[get]` | the `get` command result |
| `[port]` | port forwarding between members (`ports.published` and opened local ports): opened, closed, failed, UDP sessions |
| `[guard]` | the memory and stall watchdog: a periodic summary, a heap profile, a stall or exit report |
| `[tray]` | the tray app: node start and stop, errors |
