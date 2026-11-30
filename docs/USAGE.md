# Mesh Town usage reference

This is the reference for running a node: command-line options, the settings file, joining a town, the proxy and
exit, site checks, the node page and the log. For a short introduction see [README.md](../README.md).

In the API, the CLI and the settings file a town is called `network`.

## Running the node

If you give no subcommand (the word after `meshtown`, for example `run`), `meshtown` chooses one: `tray` in the desktop build, `run` in a build without the tray (`--no-default-features --features net-hyper`). `meshtown` never changes a subcommand that you give.

The command is named the same on every system: `meshtown` is the build with the tray, `meshtown-cli` is the build
without it (the node runs in the terminal until Ctrl+C). The examples below use `meshtown`. In the build without the tray, type `meshtown-cli` instead, for example `meshtown-cli run …`. The hints that the program prints use the command name as you started it.

```sh
meshtown network create our gaming room   # new town on the running node; this node is its admin (a second one goes to a new slot)
meshtown network create --key-only [--raw] [LABEL]...   # only print a key, no running node: the settings file gives the admin
meshtown network list                 # this computer's towns (--json for the node's reply)
meshtown network key [--raw]          # the town key (--raw: the machine form mesh2-… of the same town)
meshtown network inspect "<key or invite>"   # what a key or an invite is, without joining
meshtown network delete --yes [--net NETWORK]   # delete the town for everyone (admins only)
meshtown member list                  # the members of the town; admit, exclude, unexclude, block, unblock, admin: see Members
meshtown join "<invite or key>" [--timeout SECONDS]   # join a town on the running node, or write it into the settings file
meshtown access ifaces NAME... [--if-unset]  # which networks the node accepts connections from (see below)
MESHTOWN_KEY="<key from network create --key-only or from an admin>" \
  meshtown run [--key KEY] [--invite TEXT] [--config PATH] [--no-config] [--set PATH=VALUE]... [--site SITE]... \
  [--socks-port N] [--socks-access localhost|localnet] [--socks] [--no-socks] [--exit] [--no-exit] \
  [--block-site SITE]... [--web-port N]
```

### Joining from the terminal

`meshtown join "<invite or key>"` joins a town without opening the page. The command looks for a running node on the page port and asks it to join. The page port is `--web-port`, or else `web.port` in the settings file, or else 7777. With an invite, the command waits for a member to answer. It waits up to `--timeout` seconds (1 to 3600, default 120). The command prints the town label on stdout. Progress and hints go to stderr. If this computer is already in another town, the command adds the new town as a separate town. If this computer is already in this town, the command says so and changes nothing.

If no node answers on the port, `join` writes the town into the settings file. With a key, it writes at once. With an invite, it writes after a member answers (the same time limit). While `join` works, it holds the page port. A node that starts at that moment reports that the port is busy and does not run next to `join`. If the port is busy, run `join` again in a minute. Start the node
afterwards with `meshtown run`, the service or the icon. A settings file that cannot be read is left untouched and the
command fails. Exit codes: 0 joined (or already in the town), 1 refused, expired or timed out, 2 wrong usage.

### The town key

`--key` or `MESHTOWN_KEY` accepts a key of the form `label--word-word-group-<creator>` or a machine key `mesh2-…`. An older-format key (`mesh1-…`, or three words with a group) is no longer accepted; ask a town admin for a new invite. If neither
is given, the node reads the `network.key` field of the [settings file](#settings-file). If the settings file has no key either, the node starts anyway and waits until you join a town on the page. With `--no-config`, the node stops with an error at once (see [First run without a key](#first-run-without-a-key)).

Mesh Town splits the key at the first `--`. The left part is the label. The right part is the random part: two words from the EFF word list plus a group of 21 characters. The group has digits and letters, but not `i`, `l`, `o` or `u`.

- **The label does not affect the key.** It is a caption for telling your towns apart, so a typo in the label does
  not lead to another town. A label without a random part is an error; a random part without a label is fine.
- In the random part, Mesh Town ignores letter case. It accepts spaces or underscores instead of hyphens. It reads the letters `o`, `i` and `l` as the digits `0` and `1`. If you copy a key from a screen and mix up one of these characters, the key still opens the same town.
- If a word is not in the list, Mesh Town shows an error with that word. This helps you find a typo that you made while you copied the key.
- The random part has 130.8 bits of strength (two words, 25.8 bits, plus 21 characters, 105 bits). Mesh Town derives the key at once with a fast hash. It does not use Argon2id (a slow password hash), so it needs no large amount of memory.
- Prefer `MESHTOWN_KEY` or the settings file over `--key`: an argument is visible in the process list.

## Tray

The macOS `.app` and the `gui` builds for Linux and Windows have a tray. In these builds, `meshtown` without a subcommand starts the tray icon. The `meshtown-cli` build has no tray: `meshtown-cli run …` keeps the node in the terminal. The tray runs the node and opens the node page from its menu. On macOS and Windows the node's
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

Mesh Town keeps the node settings in `config.json`: the town key, the node secret (the permanent node ID comes from it) and the run parameters. A flag overrides the file, and the file overrides the default. This works **per field, not per file**: `--socks-port 1081` changes only the SOCKS5 port and everything else comes from the file. A flag applies to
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
  from the file.
- `--no-config` neither reads nor writes the file and works on defaults and flags. It cannot be combined with
  `--config`.
- `meshtown config path` prints the path to the settings file and runs nothing. At a normal start the path is also the
  first line of the log: `config: <path> (…)`.

The file is secret because it holds the town key and the node secret. The node creates the file with the access mode `0600` (only you can read and write it) and the directory with `0700`. Field formats, writing and versions are described in
[CONFIG-FILE.md](CONFIG-FILE.md). The node also saves domain lists, cached IP addresses of members and the shared town document on disk next to the settings file.

## First run without a key

If you give no key (no flag, no variable, no entry in the settings file), the node still starts if the node page can start. When the page is ready, the node prints the line `Mesh Town page: <address> — sign-in link…` and two more lines, and waits. While no password is set, the page address contains a one-time token:

    [node] You haven't joined a town yet. Open the Mesh Town page (its address is printed above) and click "Join with an invite" or "Create a new town".
    [node] Got an invite? In another terminal run: meshtown join "<invite>"

On the "Home" tab of the page, click "Join with an invite" or "Create a new town". The node then starts working. It does not restart the process. The node never creates a town without your action: a key appears only when you click a button on the page or run `join` or `network create`.

With `--no-config` and no key it is an error right away, without waiting. It is also an error right away if the page
did not come up (for example, the `--web-port` port is busy) and there is no key.

## Node name and invite

**Node name.** Every node has a name that other members see in the log (`[member]`) and on the node page (the entry with
`self: true` in `peers[]` of `GET /api/state`). By default the name is two words from a built-in list, for example
`finch-unwary`. At the first run, when there is no settings file yet, the node chooses them at random and writes them to the file that it creates. While the file stays in place, the name does not change. If the file is unavailable or unreadable
(`--no-config`, a corrupt file), the node derives the name from the key on every run and does not save it.

Set your own name in the `node.name` field of the settings file. The name can have up to 64 characters, and non-Latin scripts are allowed. Mesh Town removes spaces at the edges. If you save an empty name on the page, Mesh Town gives the node a random name. Mesh Town does not accept a name with a control character or a line break. The node writes the reason to the log and uses the default name for this run. It does not change the file. Names are not unique, so two nodes can have the same name.

**Invite.** On a running node, type `invite` in the terminal. To add a caption for yourself, type `invite <for whom>` (up to 64 characters). The node prints a `mesh-invite2-…` string several hundred characters long. It is **single-use and valid
for a day**. The string does not contain the town key. It holds a one-time secret, the town label and the IP addresses of up to five members. The new node receives the key from a member after that member verifies the secret. The first node that presents the invite joins. Mesh Town refuses a second attempt with the message "Another computer has already joined with this invite".

An unused invite stops being valid after a day. Nodes remove it from the shared town document once an hour and at start. Even so, give the invite to the person yourself.

The new node joins at once, without a search in the DHT (the public directory where nodes find each other):

    meshtown run --invite mesh-invite2-…
    MESHTOWN_INVITE=mesh-invite2-… meshtown run      # the same; the string is not visible in the process list

- If none of the members named in the string is online, the node logs "waiting for network members" and keeps
  retrying, for up to a day. While the node waits, the page and the tray are not available. If you need the interface at once, join from the page.
- The node writes the received key to the settings file (only `network.key` changes). After a restart, the node joins the town without an invite. With `--no-config` there is no file: the node
  warns that the key is not saved and **does not print it**. It works until a restart, and then you need a new invite.
- With `--key` of the same town the invite is not spent; with a key of another town it is an error.
- If the settings file already holds a key of another town, the invite is spent and the received key is saved as a
  separate town beside the main one (`nets/<id>/config.json` in the settings file folder). The main
  town, its key and its file stay as they were, and the node starts both. An invite of a town the node already
  has is not spent.
- The same rule applies to `--key` of another town without an invite: the node adds the town next to the main one, and the file keeps its key. If the town is already saved, the node uses its saved key. One node holds up to 8 towns (see "Several towns on one node"). If you try to add one more, the node refuses before it sends anything over the network, and the invite is not spent.
- A town added this way runs with the main town's launch flags, except `--key`.
  It starts with the sites of the main town's list and the ones typed with `--site`;
  a town that you add with an invite also remembers the IP addresses of the members from the invite, so it finds these members at start.
- The same join is available on the node page, in the "Invite you received" field. The answer comes at once,
  and "waiting for members" is shown under the field. The field accepts a key or an invite, told apart by the prefix.
- One member is enough to accept a new node. Nodes of an older version wait for a second
  confirmation and refuse such a node with `not admitted` until they are updated.

Console command:

```
invite [for whom] — a new single-use invite string for this town (valid for a day)
```

On the page, the "Invite a member" button on "Home" puts the same string on the clipboard.

## Towns and admins

Admins manage a town. They decide who is a member of it. Only an admin can invite a person, remove a member, make another member an admin or delete the town. Everyone else sees the member list and uses the town as usual.

The town creator is its first admin and the *root*. The root keeps the role permanently. Nobody can make the root a regular member. If someone tries to remove the root or take the role away, the node refuses with `creator`.

Right after creation the creator is the only admin. The page advises making a second member an admin, so that the
town can still be managed if the creator's computer is lost.

A key or an invite in the older format is refused with a message that it comes from an older version.

**Create.** If this computer is in no town, click "Create a new town" on the "Home" tab. Otherwise, click "Join or create another town". The form asks for a name and creates the town. The tray menu has the item `Add a town…`, which opens the same form.

**Command line.** `meshtown network create <label>` creates a town on the running node and prints its key. If the node already has a town, the new town goes to a second slot (a place for one town on the node). To choose a slot, use `--net <slot>`. `network create
--key-only` needs no node: it creates the settings file when there is none and prints a key whose first admin is
this computer; `--raw` prints the machine form. `network list` shows the slots, `network key` prints the saved key
(`--raw` for the machine form of the same town), `network inspect` explains a key or an invite, and `network delete
--yes` deletes a town for everyone.

**Invite.** Only an admin can create an invite. For everyone else, the page shows a note with the names of the admins instead of the button, and the tray item is disabled. If someone uses an invite that an admin did not create, the node refuses it.

**Admins.** In the member list, an admin opens the `⋯` menu of a row and chooses `Make admin` or `Make regular member`. An admin can stop being an admin with `Stop being an admin`, unless this admin is the only one. The only admin cannot leave the town or stop being an admin. The page then asks this admin to make another member an admin or to delete the town. Make a second admin soon.

**Remove.** An admin chooses `Remove from town…` for a member. The decision of one admin is enough. Mesh Town disconnects the removed node from all members. The node needs a new invite to join again.
It sees which admin removed it.

**Delete for everyone.** Choose `Delete town for everyone…` (in the row of the admin). The page asks you to type the town name. All members leave the town, including this computer. You cannot undo this. A member that was offline leaves the town automatically when it learns about the deletion.

**What a regular member sees.** The town name, the line `You and 5 others · 4 online · Admins: …` (who is in and online, then the admins), the `Admin` badge on rows,
and a greyed `Remove from town (admins only)`. A member can still leave the town and block a node on this
computer. The HTTP shape of all this is in [WEB-API.md](WEB-API.md) (sections 1.3, 1.11 and, in [WEB-API-members.md](WEB-API-members.md), 1.12).

## Several towns on one node

A node can be in up to 8 towns at once. Use it to keep devices apart: a town for your own devices, one for
the family or friends, one per client or contractor. A member of one town learns nothing about another.

**Add a town.** On the page, "+" on the "Towns" tab: "Create" asks for a name, "Join" takes an invite. The
tray has `Add a town…`. In a terminal: `meshtown network create <label>` (this computer becomes its admin) or
`meshtown join "<invite>"`. Each added town lives in `nets/<id>/config.json` next to the main settings file and
starts with the main town's launch flags except `--key`. The phone app joins a second town the same way; it
does not share ports.

**Separate in each town:** the node's identity and name (set the name in the town's "Device settings"), the member list and admins, invites, shared ports (the "Shared ports" tab shows one town), whether this node offers an exit to the town's members, and the relay: a node relays only for members of the same town and uses only them as relays.

**Shared by all towns:** the local proxy on `127.0.0.1:1080` and its exit choice (`proxy.net` names the town
whose exit list it uses), the node page and the tray. Through the proxy, `http://<device-name>.meshtown` finds devices in every town of this node. A port that a device shared with you in any of these towns opens the same way. Programs on your local network that use this proxy (`socks.access localnet`) see the same names. A local port
number can be opened only once across all towns. Open http://meshtown/ to check that the browser goes through
Mesh Town and to see the ports shared with you.

**Invite into the right town.** "Invite a member" and `invite` act on the town whose tab is open (`--net
<network>` in the terminal). An invite names its town, and Mesh Town accepts a node that joins with an invite at once. A node that joined with the town key waits as `pending` until a member accepts it on the page or with `meshtown member admit <member>`.

**Leave or remove.** A member leaves one town without touching the others ("Device settings" → "Leave town…"). An
admin removes a member from one town only; the member keeps its other towns.

Example — a contractor and one server: create `contractor` on the office PC, invite the contractor's laptop, and share port 8080 with "All members" of `contractor`. The laptop sees the office PC and that port, nothing from
`home-lab`. When the job ends, remove the laptop or delete `contractor` for everyone.

## Members

`meshtown member` works with a town's members on the running node, with the same list and actions as the page.

```sh
meshtown member list                          # who is in the town
meshtown member admit <member>                # let in a member who waits for admission
meshtown member exclude <member> [--reason TEXT]   # remove a member from the town for everyone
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

`admit`, `exclude`, `unexclude` and `admin` need the town's admin role. `block` and `unblock` don't:
a block is kept on this computer only. A refusal prints what the node said and what to do next, for example when you
pick your own computer or try to take the role from the only admin. Repeating an action that is already done
changes nothing and exits with code 0 (`Nothing changed: …`). `--reason` is up to 80 characters without control
characters; the removed member and admins see it, other members do not. On a computer an admin removed,
`status` prints `Excluded: <reason>` under the town line (`Excluded: no reason given` without one).
`--net <network>` picks the town when the computer has several. Exit codes: 0 done, 1 refused by the
node or no such member, 2 wrong command line, 3 no node running.

Admit the member who waits, on a node with its own settings file:

```sh
meshtown member list --config /etc/meshtown/config.json
meshtown member admit laptop --config /etc/meshtown/config.json
```

## When a direct connection fails (relay)

Nodes connect to each other directly, getting through their routers (NAT hole punching). When that does not
work — some mobile operators and a few routers prevent it — the node reaches the other member through a third
member of the same town, which relays the connection. Nothing has to be set up: relaying is on by default.

- **Who relays.** Any member of the town except one behind a NAT that gives every connection a different
  external port (a "random" NAT; some mobile operators do that). No public address is needed. A member starts
  relaying once it has learned its own NAT type, not immediately after start.
- **Who may use it.** Only members of the same town; your node relays only for them.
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

## Virtual network mode

On Windows, besides the proxy, the node can send the traffic of the computer, or of the apps you choose, through
itself (the virtual network switch, off by default; one UAC prompt installs the service, later starts need none). What it does,
how to turn it off and what Repair is: [TUNNEL-MODE.md](TUNNEL-MODE.md).

## Which mode to choose

The proxy modes are the default and need no administrator rights. The virtual network mode exists on Windows only.

| Mode | When to use it | What it catches | What bypasses it | Administrator rights | When Mesh Town is stopped | When the chosen exit is unreachable |
|---|---|---|---|---|---|---|
| One browser (setup address or extension) | To try it out; leaves the system alone | The sites of that browser | Every other program | Not needed | Not strict: direct; strict: closed | Not strict: direct; strict: closed |
| System proxy settings (setup address) | All browsers and programs that read the system proxy | Their TCP connections to sites | Programs without system proxy support (games, some messengers, the console, services), UDP, local addresses | Not needed | As above | As above |
| SOCKS5 set by hand | One program with its own proxy field | Only that program | Everything else | Not needed | Always closed; strictness does not apply | Not strict: direct; strict: closed |
| Virtual network (Windows only) | Programs that have no proxy setting | TCP on all ports, UDP and name lookups, of all programs or of those chosen by exe name | Programs not chosen | One Windows prompt at the first start; later the service runs by itself, also after a reboot | The virtual network is removed and everything goes direct | Not strict: direct; strict: closed |

Limits of the virtual network mode (details: [TUNNEL-MODE.md](TUNNEL-MODE.md)):

- It does not start while another VPN holds the default route.
- There is one virtual network per computer, shared by all users, including after "Switch user".
- A changed list of apps takes effect at the next switch-on.
- Apps are matched by exe name.

Strictness: the setting "Keep sites closed when Mesh Town is off" (`socks.strict`, "Strict mode" in the wizard) acts
only on the setup file (PAC), that is, on the modes "one browser" and "system proxy settings". A hand-set SOCKS5
is always closed when Mesh Town is off; the virtual network is removed on stop and everything goes direct. The setting itself:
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
server, a file share. All members of the town, or only the members you select, see the port and can open it.
No one else sees it or can open it.

Everything is in the "Shared services (ports)" section of a town's tab on the "Towns" page, in two cards. It
concerns that town only.

In "My published ports" enter a port (1 to 65535), an optional name (up to 64 characters) and "Shared with": "All
members" or "Selected members", then press "Publish port".

- Each row shows a status: "responding", "not responding" (nothing listens on the port) or "not checked yet".
- "Edit" changes the name and the audience; "Unpublish" removes the publication.

"Ports shared with you" lists the ports other members of this town published to you.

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

The same data lives in the settings file, per town:

- `ports.published` is a list of `{port, proto, name, for}`, where `for` is `"all"` or a list of full node ids;
- `ports.opened` is a list of `{node, port, proto, local}`;
- `proto` is `"tcp"` (the default when absent) or `"udp"`;
- both lists hold up to 64 entries; `(proto, port)` is unique in `ports.published`, `(proto, local)` is unique in
  `ports.opened` and across all the node's towns (see "Several towns on one node").

Opening a `local` port that another town of the node already uses is refused with 422 and the text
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

The node page is the web interface of the node: tabs, signing in, access and password reset, the API and the demo node.
See [NODE-PAGE.md](NODE-PAGE.md).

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
| `[auth]` | the handshake with a neighbor by the town secret: success or refusal |
| `[member]` | a verified member appearing or disappearing, with the short id, the neighbor's name in quotes if it sent one, and the member count |
| `[path]` | the chosen connection path to a member and the round-trip time |
| `[gossip]` | the group channel between members: inviting neighbors to it, re-invites |
| `[probe]` | the speed probe to a member: size, path, outcome |
| `[docs]` | the shared town document (checks, exit flag, country, program version): syncing with members, writing the node's own name |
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
