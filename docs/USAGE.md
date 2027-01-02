# Mesh Town usage reference

This is the reference for running a node: command-line options, the settings file, joining a town, the proxy and
exit, site checks, the Mesh Town page and the log. For a short introduction see [README.md](../README.md).

In the API and in the settings file, a town is called `network`. The CLI says `town`. The old names `network` and `--net` still work.

## Running the node

If you give no subcommand (the word after `meshtown`, for example `run`), the desktop build starts `tray`. A build without the tray (`--no-default-features --features net-hyper`) prints the help. To run a node with it, type `run`. `meshtown` never changes a subcommand that you give.

The program name depends on the build. `meshtown` is the build with the tray. `meshtown-cli` is the build without it: the node runs in the terminal until Ctrl+C.

The examples below use `meshtown`. In the build without the tray, type `meshtown-cli` instead, for example `meshtown-cli run …`. The hints that the program prints use the command name as you started it.

```sh
meshtown town create our gaming room   # new town on the running node; this node is its admin and stays in its other towns
meshtown town create --key-only [--raw] [NAME]...   # only print a new town key; no running node, the admin is the computer of the settings file
meshtown town list                 # this computer's towns (--json for the node's reply)
meshtown town key [--raw]          # the town key (--raw: the machine form mesh2-… of the same town)
meshtown town inspect "<key or invite>"   # what a key or an invite is, without joining
meshtown town delete --yes [--town TOWN]   # delete the town for everyone (admins only)
meshtown member list                  # the town members; admit, exclude, unexclude, block, unblock, admin, log: see Members
meshtown join "<invite or key>" [--timeout SECONDS]   # join a town on the running node, or write it into the settings file
meshtown access ifaces NAME... [--if-unset]  # which networks the node accepts connections from (see below)
meshtown status [--wait-online [--timeout SECONDS]]   # the towns of the running node and whether they are online
meshtown stop                      # stop the running node
meshtown invite [--for NOTE]       # print a single-use invite to the town
meshtown leave --yes               # leave the town; its files stay on this computer in another folder (see Several towns on one node)
meshtown open [--print]            # open the Mesh Town page in the browser, or print a sign-in link
meshtown password reset            # remove the page password, sign everyone out and print a one-time sign-in link
MESHTOWN_KEY="<key from town create --key-only or from an admin>" \
  meshtown run [--key KEY] [--invite TEXT] [--config PATH] [--no-config] [--set PATH=VALUE]... [--site SITE]... \
  [--socks-port N] [--socks-access localhost|localnet] [--socks] [--no-socks] [--exit] [--no-exit] \
  [--block-site SITE]... [--web-port N]
```

With `run`, `--web-port 0` takes any free port for the Mesh Town page.

`status --wait-online` waits until the first town is online; add `--town` to wait for another one. If Mesh Town is not running, the command waits for it to start. It waits up to `--timeout` seconds (default 60).

### Joining from the terminal

`meshtown join "<invite or key>"` joins a town without opening the page. The command looks for a running node on the page port and asks it to join. The page port is `--web-port`, or else `web.port` in the settings file, or else 7777.

Other users of the computer can see the key or the invite in the process list. On a shared computer, join on the page or use `meshtown run` with a variable (see [Node name and invite](#node-name-and-invite)).

With an invite, the command waits for a member to answer, up to `--timeout` seconds (1 to 3600, default 120). The command prints the town label on stdout. Progress and hints go to stderr. If this computer is already in another town, the command adds the new town as a separate town. If this computer is already in this town, the command says so and changes nothing.

If no node answers on the port, `join` writes the town into the settings file. With a key, it writes at once. With an invite, it writes after a member answers (the same time limit).

While `join` works, it holds the page port. A node that starts at that moment reports that the port is busy and does not run next to `join`. If the port is busy, run `join` again in a minute.

Start the node afterwards with `meshtown run`, the service or the icon. A settings file that cannot be read is left untouched and the command fails. Exit codes: 0 joined (or already in the town), 1 refused, expired or timed out, 2 wrong usage.

### The town key

`--key` or `MESHTOWN_KEY` accepts a key of the form `label--word-word-group-<creator>` or a machine key `mesh2-…`. An older-format key (`mesh1-…`, or three words with a group) is no longer accepted; ask a town admin for a new invite.

If you give neither, the node reads the `network.key` field of the [settings file](#settings-file). If the file has no key either, the node starts and waits until you join a town on the page. With `--no-config`, the node stops with an error at once (see [First run without a key](#first-run-without-a-key)).

Mesh Town splits the key at the first `--`. The left part is the label. The right part is the random part: two words from the EFF word list plus a group of 21 characters. The group has digits and letters, but not `i`, `l`, `o` or `u`.

- **The label does not affect the key.** It is a caption for telling your towns apart, so a typo in the label does
  not lead to another town. A label without a random part is an error; a random part without a label is fine.
- In the random part, Mesh Town ignores letter case. It accepts spaces or underscores instead of hyphens. It reads the letters `o`, `i` and `l` as the digits `0` and `1`. So if you mix up these characters when you copy a key, the key still opens the same town.
- If a word is not in the list, Mesh Town shows an error with that word. This helps you find a typo that you made while you copied the key.
- The random part has 130.8 bits of strength (two words, 25.8 bits, plus 21 characters, 105 bits). Mesh Town derives the key at once with a fast hash. It does not use Argon2id (a slow password hash), so it needs no large amount of memory.
- Prefer `MESHTOWN_KEY` or the settings file over `--key`: an argument is visible in the process list.

## Tray

The macOS `.app` and the `gui` builds for Linux and Windows have a tray. In these builds, `meshtown` without a subcommand starts the tray icon. The `meshtown-cli` build has no tray.

The tray runs the node. Its menu item **Open Mesh Town…** opens the Mesh Town window. If the window cannot start, the tray opens the browser. The tray starts without the window. The window opens by itself only when the node has no town yet. If you start Mesh Town again while the tray runs, the window opens or comes to the front. When a new member joins your main town, the tray shows the notification "Member joined" with the name of the member. The menu item **About Mesh Town <version>…**, above **Quit**, opens the "About" tab of the page.

On macOS and Windows the node writes its log to `meshtown.log` and the tray to `meshtown-tray.log`, both in the settings folder. Linux does not write these files. For the macOS package see [platforms/macos/build/README.md](../platforms/macos/build/README.md).

## Start at login

The "Start at login" switch on the Settings tab of the Mesh Town page makes the tray start when you sign in. It is available in the tray builds (the macOS `.app`, the `gui` builds for Linux and Windows). Saving the switch creates or removes a per-user entry, which you can also remove by hand:

- macOS: `~/Library/LaunchAgents/<label>.plist` (a LaunchAgent);
- Linux: `~/.config/autostart/meshtown.desktop` (or under `$XDG_CONFIG_HOME`). In a Flatpak, Mesh Town asks the Background portal and makes no autostart file;
- Windows: the value `Mesh Town` under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`.

If you switch the entry off in the system settings, the page shows the switch as off. On Windows a console window may
flash briefly at sign-in.

## Settings file

Mesh Town keeps the node settings in `config.json`: the town key, the node secret (the permanent node ID comes from it) and the run parameters.

A flag overrides the file, and the file overrides the default. This works **per field, not per file**: `--socks-port 1081` changes only the proxy port and everything else comes from the file. A flag applies to one run and does not change the file.

Where the file is looked for (the first rule that applies wins):

1. `--config PATH`, as given;
2. the `MESHTOWN_CONFIG` variable, as given (the flag is stronger than the variable);
3. `config.json` next to the program, if it is there (portable mode: a flash drive, a folder on a router);
4. otherwise the standard place: Windows `%APPDATA%\meshtown\config.json`; macOS `~/Library/Application Support/meshtown/config.json`; Linux as root `/etc/meshtown/config.json` (`/opt/etc/meshtown/config.json` when the program is in `/opt/bin`, as with Entware); Linux as an ordinary user `$XDG_CONFIG_HOME/meshtown/config.json`, or `~/.config/meshtown/config.json` if that is unset.

What the flags and the subcommand do:

- First run with no file: the node creates it (in the standard place or at `--config`) with **defaults and a new node secret**, not with the flags you typed. Flags describe this run, not permanent settings. A restart takes the secret from the file, so the node identifier stays the same.
- `--set <path>=<value>` (repeatable) sets any stored field for this run only, such as `--set probe.interval_sec=20`; the value is JSON (`20`, `true`, `null`) or a plain string. The file is not changed. To store a value, run `meshtown config set <path> <value>`; `meshtown config get [<path>]` shows the values, from the running node or from the file.
- `--no-config` neither reads nor writes the file and works on defaults and flags. It cannot be combined with
  `--config`.
- `meshtown config path` prints the path to the settings file and runs nothing. At a normal start the path is also the
  first line of the log: `config: <path> (…)`.

The file is secret because it holds the town key and the node secret. The node creates the file with the access mode `0600` (only you can read and write it) and the folder with `0700`.

[CONFIG-FILE.md](CONFIG-FILE.md) describes field formats, writing and versions. The node also saves domain lists, members' cached IP addresses and the shared town document next to the settings file.

## First run without a key

If you give no key (no flag, no variable, no entry in the settings file), the node still starts if the Mesh Town page can start. When the page is ready, the node prints the line `Mesh Town page: <address> — sign-in link…` and two more lines, and waits. While no password is set, the page address contains a one-time token:

    [node] You haven't joined a town yet. Open the Mesh Town page at the address above. Then click "Join with an invite" or "Create a new town".
    [node] If you have an invite, run this in another terminal: meshtown join "<invite>"

On the "Home" tab of the page, click "Join with an invite" or "Create a new town". The node then starts working without a process restart. The node never creates a town without your action. A key appears only when you click a button on the page or run `join` or `town create`.

With `--no-config` and no key it is an error right away, without waiting. It is also an error right away if the page
did not come up (for example, the `--web-port` port is busy) and there is no key.

## Node name and invite

**Node name.** Every node has a name that other members see in the log (`[member]`) and on the Mesh Town page (the entry with `self: true` in `peers[]` of `GET /api/state`).

By default the name is two words from a built-in list, for example `finch-unwary`. At the first run, the node chooses them at random and writes them to the new settings file. While the file stays in place, the name does not change. If the file is unavailable or unreadable (`--no-config`, a corrupt file), the node derives the name from the key on every run and does not save it.

Set your own name in the `node.name` field of the settings file. The name can have up to 64 characters, and non-Latin scripts are allowed. Mesh Town removes spaces at the edges. If you save an empty name on the page, Mesh Town gives the node a random name.

Mesh Town does not accept a name with a control character or a line break. The node writes the reason to the log, uses the default name for this run and does not change the file. Names are not unique.

**Invite.** On a running node, type `invite` in the terminal. To add a note for yourself, type `invite <for whom>` (up to 64 characters). The node prints a `mesh-invite2-…` string several hundred characters long. It is **single-use and valid for a day**.

The string does not contain the town key. It holds a one-time secret, the town label and the addresses of up to five members. The new node receives the key from a member after that member verifies the secret. The first node that presents the invite joins. Mesh Town refuses a second one with "This invite no longer works: another computer has already joined with it, or an admin revoked it".

An unused invite stops being valid after a day. Nodes remove it from the shared town document once an hour and at start. Even so, give the invite to the person yourself.

To revoke an unused invite, open the Members tab of the town. In "Pending invites", choose "Revoke" in the row of the invite. Any admin can revoke any invite. After that, nobody can join with it. This does not remove a person who has already joined. The computer of another admin learns about the revocation when it connects to the town. Until then, it can still let a newcomer in. To remove a member, see [Towns and admins](#towns-and-admins).

The new node joins at once, without a search in the DHT (the public directory where nodes find each other):

    meshtown run --invite mesh-invite2-…
    MESHTOWN_INVITE=mesh-invite2-… meshtown run      # the same; the string is not visible in the process list

- If none of the members named in the string is online, the node logs "waiting for network members" and keeps retrying, for up to a day. While the node waits, the page and the tray are not available. If you need them at once, join from the page.
- The node writes the received key to the settings file (only `network.key` changes). After a restart, the node joins the town without an invite. With `--no-config` there is no file: the node warns that the key is not saved and **does not print it**. It works until a restart, and then you need a new invite.
- With `--key` of the same town the invite is not spent; with another town's key it is an error.
- If the settings file already holds another town's key, the invite is spent and the received key is saved as a separate town beside the main one (`nets/<id>/config.json` in the settings file folder). The main town, its key and its file stay as they were, and the node starts both. An invite of a town the node already has is not spent.
- The same rule applies to `--key` of another town without an invite: the node adds the town next to the main one, and the file keeps its key. If the town is already saved, the node uses its saved key.
- One node holds up to 8 towns (see "Several towns on one node"). If you try to add one more, the node refuses before it sends anything over the network, and the invite is not spent.
- A town added this way runs with the main town's launch flags, except `--key`. It starts with the sites of the main town's list and the ones typed with `--site`; a town that you add with an invite also remembers the IP addresses of the members from the invite, so it finds these members at start.
- The same join is available on the Mesh Town page, in the "Invite you received" field. The answer comes at once,
  and "waiting for members" is shown under the field. The field accepts a key or an invite, told apart by the prefix.
- One member is enough to accept a new node. Nodes of an older version wait for a second
  confirmation and refuse such a node with `not admitted` until they are updated.

Console command:

```
invite [for whom] — a new single-use invite string for this town (valid for a day)
```

The tray item "Invite a member" puts the string on the clipboard at once. On the page, click "Invite a member" on the "Home" tab. Type a name for the invite and click "Create invite". A window with the invite opens. Choose how to send the invite:

- "Text" shows the `mesh-invite2-…` string. "Copy with instructions" copies the string together with the steps for the new member. "Copy invite" copies only the string. "Share invite…" opens the share window of the system. This button is there only if the browser or the app can share text.
- "QR code" shows the same invite as a picture. On Android, the new member taps "Scan QR" in the Mesh Town app and points the camera at it. If the invite is too long for a QR code, the window tells you to send it as text.

## Towns and admins

Admins manage a town. They decide who is a member of it. Only an admin can invite a person, remove a member, make another member an admin or delete the town. Everyone else sees the member list and uses the town as usual.

The town creator is its first admin and the *root*. The root keeps the role until it leaves the town. Nobody can make the root a regular member. If someone tries to remove the root or take the role away, the node refuses with `creator`.

Right after creation the creator is the only admin. The page advises making a second member an admin, so that the
town can still be managed if the creator's computer is lost.

A key or an invite in the older format is refused with a message that it comes from an older version.

**Create.** If this computer is in no town, click "Create a new town" on the "Home" tab. Otherwise, click "Join or create another town". The form asks for a name and creates the town. The tray menu has the item `Add a town…`, which opens the same form.

**Command line.** `meshtown town create <label>` creates a town on the running node. To also print the town key, add `--show-key`. If the node already has a town, the new town goes to a separate slot (a place for one town on the node).

To choose a town, use `--town <TOWN>`. TOWN is the name, the number or the first 4 or more characters of the ID.

- `town create --key-only` needs no node. It creates the settings file when there is none and prints a key whose first admin is this computer. `--raw` prints the machine form.
- `town list` shows the slots.
- `town key` prints the saved key (`--raw` for the machine form of the same town).
- `town inspect` explains a key or an invite.
- `town delete --yes` deletes a town for everyone.

**Invite.** Only an admin can create an invite. For everyone else, the page shows a note with the names of the admins instead of the button, and the tray item is disabled. If someone uses an invite that an admin did not create, the node refuses it.

**Admins.** In the member list, an admin opens a row's `⋯` menu and chooses `Make admin` or `Make regular member`. An admin can stop being an admin with `Stop being an admin`, unless this admin is the only one.

The only admin cannot leave the town or stop being an admin. The page then asks this admin to make another member an admin or to delete the town. Make a second admin soon.

**If the town creator leaves.** The creator is the member that created the town. The creator can leave when the town has another admin. Nobody can take the place of the creator. The other admins can still invite and remove members, but only the creator's computer confirms the removal of an admin. If the creator comes back, they join as a regular member. The page says this before the creator leaves. The command `meshtown leave --yes` does not.

**Remove.** An admin chooses `Remove from town…` for a member. One admin's decision is enough. Mesh Town disconnects the removed node from all members. It sees which admin removed it.

The removed node needs an invite to join again. An unused invite from before the removal works too. The window for the removal names such invites. In "Pending invites", revoke the ones that this person can have. If you remove an admin that you do not trust, do it on the computer of the town creator. [ARCHITECTURE.md](ARCHITECTURE.md#town-administration) describes the other case.

**Delete for everyone.** Choose `Delete town for everyone…` (in the admin's row). The page asks you to type the town name. All members leave the town, including this computer. You cannot undo this. A member that was offline leaves the town automatically when it learns about the deletion.

**What a regular member sees.** The town name, the line `You and 5 others · 4 online · Admins: …` (who is in and online, then the admins), the `Admin` badge on rows, and a greyed `Remove from town (admins only)`. A member can still leave the town and block a node on this computer. The HTTP shape of all this is in [WEB-API.md](WEB-API.md) (sections 1.3, 1.11 and, in [WEB-API-members.md](WEB-API-members.md), 1.12).

## Several towns on one node

A node can be in up to 8 towns at once. Use it to keep devices apart: a town for your own devices, one for
the family or friends, one per client or contractor. A member of one town learns nothing about another.

**Add a town.** On the page, "+" on the "Towns" tab: "Create" asks for a name, "Join" takes an invite. The tray has `Add a town…`. In a terminal: `meshtown town create <label>` (this computer becomes its admin) or `meshtown join "<invite>"`. Each added town lives in `nets/<id>/config.json` next to the main settings file and starts with the main town's launch flags except `--key`. The phone app joins a second town the same way; it does not share ports.

**Separate in each town:**

- the node's identity and name (set the name on the town's "This computer" tab);
- the member list, the admins and the invites;
- shared ports (the "Shared ports" tab shows one town);
- whether this node offers an exit to the town's members;
- the relay: a node relays only for members of the same town and uses only them as relays.

**Shared by all towns:** the local proxy on `127.0.0.1:1080` and its exit choice (`proxy.net` names the town whose exit list it uses), the Mesh Town page and the tray.

- Through the proxy, `http://<device-name>.meshtown` finds devices in every town of this node. A port that a device shared with you in any of these towns opens the same way.
- Programs on your local network that use this proxy (`socks.access localnet`) see the same names.
- A local port number can be opened only once across all towns.
- Open http://meshtown/ to check that the browser goes through Mesh Town and to see the ports shared with you.

**Invite into the right town.** "Invite a member" and `invite` act on the town whose tab is open (`--town
<town>` in the terminal). An invite names its town, and Mesh Town accepts a node that joins with an invite at once. A node that joined with the town key waits as `pending` until a member accepts it on the page or with `meshtown member admit <member>`.

**Leave or remove.** A member leaves one town without touching the others ("This computer" → "Leave town…"). An
admin removes a member from one town only; the member keeps its other towns.

**Files of a town that you left.** Mesh Town does not delete them. It moves them to the folder `nets/left-…` next to
`config.json` (see "Left towns" in [CONFIG-FILE.md](CONFIG-FILE.md)). The folder still holds the town key and the node
secret. To delete this data, delete the folder.

**Stop sharing.** When the owner stops sharing a port or device, removes a member from its audience, or changes the address of a device, the open connections to it end at once.

Example — a contractor and one server. Create `contractor` on the office PC and invite the contractor's laptop. Share port 8080 with "All members" of `contractor`. The laptop sees the office PC and that port, nothing from `home-lab`. When the job ends, remove the laptop or delete `contractor` for everyone.

## Members

`meshtown member` works with a town's members on the running node, with the same list and actions as the page.

```sh
meshtown member list                          # who is in the town
meshtown member admit <member>                # let in a member who waits for admission
meshtown member exclude <member> [--reason TEXT]   # remove a member from the town for everyone
meshtown member unexclude <member>            # cancel a removal that you made on this computer
meshtown member block <member>                # refuse connections with a member, on this computer only
meshtown member unblock <member>
meshtown member admin <member> [--revoke]     # make a member an admin, or take the role away
meshtown member log <member>                  # print the log of a member's device
meshtown member log phone > phone.log         # keep it in a file
```

`member log` prints the report of another device: its version, state and log. The device gives it only to members that it chose, and it must be online.

On the device that you want to read, choose who can read the log:

- In the phone or TV app, open About and turn on "Let members read this log". After you turn it on, nobody can read the log yet. Choose a member, or choose "All members".
- On a computer, run `meshtown config set log.readers all`. The value can also be a JSON list of node ids, or `null` for nobody (the default).

With two or more towns, make the choice in each town. A chosen member gets the log of all towns and the state of the main town.

The command removes control characters from the text. If the report does not arrive whole, the command keeps what it printed, says `The log is not complete: the connection closed before the end.` and exits with code 1. Write a large log to a file: if the reader of the output stops for more than 30 seconds, the device stops the transfer and the log is not complete. `member log` has no `--json` form.

`member list` prints one row per member; the name is the last column, so `awk '{print $1}'` gives the ids:

| Column | Meaning |
|---|---|
| `ID` | The first ten digits of the member's ID |
| `STATUS` | `member`, `pending` (waits to be accepted), `unlisted` or `excluded` |
| `ONLINE` | `yes` when the member is connected now |
| `ADMIN` | `yes` for an admin |
| `BLOCKED` | `yes` when this computer blocked the member |
| `NAME` | The node's name, or `-`; this computer's row ends with `(this computer)` |
| `REASON` | The reason an admin gave when removing the member. Only admins and the removed computer see it. `(not given)` means that the admin gave no reason. `-` means that you cannot see the reason. |

The head is always printed. A summary and, for an admin, a hint about waiting members go to stderr. `--json`
prints the node's reply instead of the table.

**`<member>`** is a name or the start of an id from `member list`. The command ignores letter case in a name. An id start has at least four hex digits (0 to 9 and a to f).

If a name and an id start match different members, the command uses the name. If several members match, the command does nothing, lists the candidates and exits with code 1. Then repeat it with a longer start of the id. If the id is not in the list, the command refuses it.

`admit`, `exclude`, `unexclude` and `admin` need the admin role in the town. `block` and `unblock` do not need it, because a block stays on this computer only.

- If you choose your own computer or try to take the role from the only admin, the command refuses. It prints what the node said and what to do next.
- `unexclude` cancels only the removal that this computer made. If another admin also removed the member, the member stays removed. The command then names that admin and exits with code 1. To accept the member again, run `meshtown member admit <member>`.
- Repeating an action that is already done changes nothing and exits with code 0 (`Nothing changed: …`).
- `--reason` can have up to 80 characters and no control characters. Only the removed member and the admins see it.
- If an admin removed this computer, `status` prints `Removed by an admin: <reason>` under the town line. Without a reason it prints `Removed by an admin: no reason given`.
- If the computer is in several towns, `--town <town>` chooses the town.

Exit codes: 0 done, 1 refused by the node or no such member, 2 wrong command line, 3 no node running.

Accept the member who waits, on a node with its own settings file:

```sh
meshtown member list --config /etc/meshtown/config.json
meshtown member admit laptop --config /etc/meshtown/config.json
```

## When a direct connection fails (relay)

Nodes connect to each other directly and find a way through their routers (NAT hole punching). NAT is the router function that lets many devices share one internet address. Some mobile operators and a few routers block this method.

Then the node connects through a third member of the same town. This member is a relay: it forwards the traffic. You do not need to set up anything. Relaying is on by default.

- **Who relays.** Any town member can relay, except a member behind a NAT that gives every connection a different external port (a "random" NAT). Some mobile operators use such a NAT. The relay needs no public address. A member can relay only after it has learned its own NAT type, which takes some time after start.
- **Who may use it.** Only members of the same town; your node relays only for them.
- **What the relaying member sees.** The two members encrypt the traffic end to end, so no one between them can read it. The relaying member sees which members it connects, when they send data and how much. It cannot see the content.
- **What the page shows.** In the member list and next to an exit, the path reads `direct` or
  `through another member`. The relayed side does not learn which member relays.
- **Turning it off.** Set `"net": { "relay": "off" }` in the settings file (see [CONFIG-FILE.md](CONFIG-FILE.md), section 8.3). Then the node neither uses nor serves a relay. The change takes effect after the node restarts, also when you save it on the Mesh Town page or through the API.
- **When it does not help.** If every member is behind a random NAT and the direct connection fails, the node has no other way to connect. The node finds a relay without a public address by its key in the DHT (the public directory where nodes find each other). This can take some time. See [LIMITATIONS.md](LIMITATIONS.md).

## Domain list

Every node has its own domain list. The node keeps the list only on this computer and does not send it to other members. The results of site checks (with the site name) still reach all members. The member columns in the "Site checks" section of the "Sites" tab show these results.

To add a domain at start, use `--site`. You can repeat the flag:

```sh
meshtown run --site example.com --site example.org
```

On a running node, type one command per line in the terminal (the node reads the commands from stdin):

```
domains add example.com
domains remove example.com
domains list
```

The node accepts domains in ASCII form only. Enter a non-Latin domain as `xn--…`. Adding and removing affect only this node. With a settings file, the node keeps the list next to that file, and the list stays after a restart. Without it (`--no-config`), the node loses the list when it stops.

## Proxy and exit

The node runs a local proxy on `127.0.0.1:1080`. A proxy is a program that opens connections for other programs. This proxy speaks SOCKS5 and HTTP on one port and tells them apart by the first byte. To change the port, use `--socks-port`. To turn the proxy off, use `--no-socks`.

The HTTP side understands `CONNECT host:port` and a request with an absolute URI `http://…`. One HTTP connection serves one request. A browser or `curl` asks for a domain. The node chooses a path and forwards the data:

```
curl -x socks5h://127.0.0.1:1080 https://example.com/
curl -x http://127.0.0.1:1080 https://example.com/
```

Use `socks5h` (with the `h`). Then the node looks up the name's IP address. With `socks5`, `curl` looks up the IP address with the system resolver and gives the node the IP address. In both cases the node chooses the path by the same rule.

**Path choice.** The exit list is the settings field `route.exits`, an array of node IDs in priority order.

- If the list is empty, the node connects to the site directly.
- Otherwise the node tries the exits in list order. It never tries itself. It tries only members that are online and work as an exit. The node tries the next exit only if the connection to the chosen exit did not open. Every response code that an exit sends is final.
- If no chosen exit is online and `socks.strict` is off, the node connects directly. If `socks.strict` is on, the program gets a refusal with code 4 ("host unreachable").

To choose an exit, click a tile on the Home page, click "Use as exit" on the "Towns" tab or use "Choose an exit" in the tray:

- The tray shows a submenu for each country. "Any" in a submenu chooses any exit of this country (`route.country`). A member name chooses this member.
- When a country has two or more exits, or you chose a country, the "Choose an exit" card on the Home page groups the exits by country. The "Any in" tile of a group chooses the country.

You can also edit the list through `PUT /api/config` (`config.route.exits`). The change applies without a restart. There is no automatic choice by operator. Use `exit.internal_net` to let an exit reach the sites and address ranges of its own network ([CONFIG-FILE.md](CONFIG-FILE.md)).

**Working as an exit.** A node serves other members as an exit, whatever its own `route.exits` says. It accepts a request only from a member that has completed the handshake (the check of the town secret).

If the address is public, it serves any domain on any port. It refuses these addresses with code 7: private, loopback (this computer), link-local, CGNAT (shared by an internet provider), multicast, the other addresses of the exit computer and its public IPv4 address. The sites and ranges in `exit.internal_net` are open to every member.

When an admin removes a member, or you block a member on the exit computer, the exit closes the open connections of that member. The member can open no new stream.

To turn the exit off, use `--no-exit`, type `exit off` in the terminal, or use the Mesh Town page. To choose the network interface (the network connection) that exit traffic leaves through, set `exit.interface` in the settings file (see [CONFIG-FILE.md](CONFIG-FILE.md)).

`--socks-access` sets who can reach the proxy: `localhost` (this computer only, the default) or `localnet` (the local network too). To change it on a running node, use `meshtown access proxy localhost|localnet`. If Mesh Town runs, the command restarts it.

A phone or tablet without the Mesh Town app can use a node's proxy through "Phone access": see [PHONE-ACCESS.md](PHONE-ACCESS.md).

`--set probe.full_cycle=true` is a testing option. It tests the speed with 1 MiB to all members, not only to the chosen exit.

`meshtown access ifaces NAME...` sets the network interfaces that the node accepts connections from, for the proxy and for the page together (`socks.ifaces` and `web.ifaces`). `NAME` is an interface name such as `br-lan`, the single word `auto` (automatic) or `*` (no restriction).

If the node is running, the command applies the change through `PUT /api/config`. Otherwise the command writes the settings file (`--config PATH`; `--web-port N` names the running node's page). With `--if-unset`, the command writes only if the file has neither field yet. Use this in autostart scripts.

If you give no action, `meshtown access` prints who can reach the page and the proxy, and on which networks (`page localnet`, `proxy localhost`, `ifaces auto`). `--json` prints the same four values in the `config` document format. `meshtown access page localhost|localnet` and `meshtown access proxy localhost|localnet` change the first two. The page default is `localnet`.

`--block-site SITE` (you can repeat it) affects only the site checks (see below). The node treats the domain as blocked and does not check it. The flag does not change the path choice.

Console commands:

```
socks              — what the SOCKS5 server listens on and whether the node works as an exit
route <domain>     — which path the node would pick now, without opening a connection
get <domain>       — request https://<domain>/ through its own SOCKS5
exit on | exit off — turn working as an exit on or off
```

## Virtual network mode

On Windows, macOS and Linux, the node can also send the whole computer's traffic through Mesh Town, or only the traffic of apps that you choose. This is the virtual network mode. It is off by default.

At the first start, the system asks once for administrator rights and installs the service: on Windows in a UAC window (User Account Control), on macOS and Linux in a password window. Later starts do not ask. If you do not allow administrator rights, the mode stays off, and the node does not ask again at its next start. To stop the mode while it turns on, click "Cancel" on the "Home" tab.

On Linux the mode needs systemd. Flatpak, router, ARMv7 and MIPS builds, and `meshtown-cli` for macOS and Windows, do not have it. For details, see [TUNNEL-MODE.md](TUNNEL-MODE.md): what the mode does, how to turn it off and what "Repair" does.

## Which mode to choose

The proxy modes are the default and need no administrator rights. The virtual network mode exists on Windows, macOS and Linux only.

| Mode | When to use it | What it catches | What bypasses it | Administrator rights | When Mesh Town is stopped | When the chosen exit is unreachable |
|---|---|---|---|---|---|---|
| In one browser (setup address or proxy extension) | To test Mesh Town. It does not change your system settings. | The sites of that browser | Every other program | Not needed | Sites open directly. With "Never open sites directly" on, they do not open. | Sites open directly. With "Never open sites directly" on, they do not open. |
| In all apps (system proxy settings, setup address) | All browsers and programs that read the system proxy | Their TCP connections to sites | Programs without system proxy support (games, some messengers, the console, services), UDP, local addresses | Not needed | As above | As above |
| SOCKS5 set by hand | One program with its own proxy field | Only that program | Everything else | Not needed | Sites do not open. "Never open sites directly" does not apply. | Sites open directly. With "Never open sites directly" on, they do not open. |
| As a virtual network (Windows, macOS, Linux) | Programs that have no proxy setting | TCP on all ports, UDP and name lookups, of all programs or of those you choose | Programs not chosen | One prompt at the first start (a Windows prompt or a password window). Later the service starts without a prompt, also after a reboot. | The virtual network is removed and everything goes direct. With "Keep apps offline" on, the apps stay offline. | Sites open directly. With "Never open sites directly" on, they do not open. |

Limits of the virtual network mode (details: [TUNNEL-MODE.md](TUNNEL-MODE.md)):

- It does not start while another tunnel, for example a VPN client, uses the default route (the path for all internet traffic).
- There is one virtual network per computer. All users share it, also after "Switch user".
- A changed list of apps applies at once to new connections.
- To switch the mode on or off in the console, run `meshtown vpn on` or `meshtown vpn off`. To see its state, run `meshtown vpn status` (add `--json` for a machine-readable answer).
- When Mesh Town is not running, `vpn off` saves the setting and tells the service to let the chosen apps go online. If another program turned the virtual network on, it stays on.
- On Linux, `vpn on` installs the service with `sudo` when it is not installed. Run it in a terminal.
- To see or change the list of apps in the console, run `meshtown vpn apps list`, `meshtown vpn apps add <APP>...` or `meshtown vpn apps remove <APP>...`.
- An app in the list is a program file name or a full path. On macOS it can be an `.app` name, and a line that ends with `/` is a folder. On macOS and Linux, the page also lists the installed apps to pick from.

**SSH on Linux.** `vpn on` and `config set tunnel.enabled true` can refuse in an SSH session, because the mode can cut the way back to your computer. For the cases and what to do, see [TUNNEL-MODE.md](TUNNEL-MODE.md#ssh-on-linux).

The setting "Never open sites directly" (`socks.strict`) keeps sites closed for browsers that use the setup address (PAC) while Mesh Town is stopped. It also makes the node refuse a request that needs an offline exit. Without it, such sites open directly. The step-by-step setup uses the same name.

A SOCKS5 proxy that you enter by hand never opens sites while Mesh Town is stopped. In the virtual network mode, Mesh Town removes the virtual network when it stops. The apps then go directly or, with "Keep apps offline" on, stay offline. For the setting itself, see [CONFIG-FILE.md](CONFIG-FILE.md).

## Site checks

The node checks every domain in its list and sends the result to all members. A check has four steps:

1. DNS: the node looks up the IP address with its own request over HTTPS.
2. TCP: the connection.
3. TLS: the secure channel, with the real server name.
4. HTTP: the request.

The result is one of these classes: `opens`, `blocked: address spoofed`, `blocked by ISP`, `blocked for this country`, `blocked as a bot`, `site is down`.

Console commands:

```
check example.com
checks
```

The check does not use the system resolver. The address of the DoH server (DNS over HTTPS) is numeric (`checks.doh_server`, `1.1.1.1:443` by default). The check takes the domain's IP address from this server's answer. If the answer holds an address from the fake-IP pool (`198.18.0.0/15`), the check rejects it and opens no connection.

`--set checks.provider_dns=192.168.1.1:53` adds a comparison with your internet provider's DNS server. If the answers differ, the class is `blocked: address spoofed`. The node uses the provider's answers for nothing else.

`--set checks.enabled=false` turns the site checks off. The node keeps only the domain list.

## Shared ports

A member can share a port of a program that runs on this computer and listens on `127.0.0.1`: a web page, an SSH server, a file share. All town members, or only the members you choose, can see the port and open it. No one else can.

Everything is in the "Shared ports" section of a town's tab on the "Towns" page. The section has two cards for ports and two cards for sites (see "Site names"). It shows only that town.

In "Ports I share", enter a port (1 to 65535). If you want, enter a name (up to 64 characters). In "Shared with", choose "All members" or "Selected members". Then click "Share port".

- Each row shows a status: "an app answered", "no app answered" (nothing listens on the port), "not checked yet" or "not checked for UDP".
- "Edit" changes the name and "Shared with". "Stop sharing" removes the port from the list of shared ports.

To share a device of your local network, choose "Another device" in "Share from" and write its address, for example `192.168.1.50:80`. The address can also be that of a device on another VPN of this computer. If you leave the port empty, the page takes the port of the device.

The other members see the device as a port of this computer, and the device sees their connections as coming from this computer. The row shows the address of the device under the port number. Its status is "the device answered" or "the device did not answer".

In "Edit" you can change the address, or move the row between "This computer" and "Another device". The node refuses closed addresses and its own addresses.

"Ports shared with you" lists the ports that other members of this town shared with you.

- Click an address to open it. This works in a browser that is set up to use Mesh Town. Type addresses with `http://` at the start.
- For other programs, click "Open on this computer". The node starts a TCP listener (a part of the node that waits for connections) on `127.0.0.1:<number>`. The default number is the member's port plus 2000 (80 becomes 2080). You can type another number. "Close" stops the listener.
- If the number is busy, the row says to choose another number.
- Browsers block some ports. Mesh Town marks such a row "not for the browser". For these ports, use "Open on this computer".

A port is TCP or UDP. When you share a port, choose the protocol. For a UDP port the node starts a UDP listener on `127.0.0.1:<number>` instead, and the row has no browser address. UDP port status is always "not checked for UDP". If the sharing node is too old to serve UDP, the row says so after the first attempt.

A TCP and a UDP port of the same number are two separate shared ports. For UDP port limits and behavior, see [Limitations](LIMITATIONS.md).

The settings file holds the same data for each town:

- `ports.published` is a list of `{port, proto, name, for}`, where `for` is `"all"` or a list of full node ids;
- `ports.devices` is a list of `{port, proto, name, address, for}`: a device of the local network that this node shares as a port; `address` is a private IPv4 with a port, for example `192.168.1.50:80`; the node refuses other addresses, its own addresses, and `100.100.100.0/24`;
- `ports.sites` is a list of `{name, ports, for}`: a host name that this node looks up for the members of the town, and
  1 to 16 TCP ports. Members see the name and the ports in the shared data. Names are unique in the list;
- `ports.used_sites` is a list of `{node, name}`: a site name of another member that this node uses, and the member that
  hosts it. A name is in one town only, and it has one host in the list;
- `ports.opened` is a list of `{node, port, proto, local}`;
- `proto` is `"tcp"` (the default when absent) or `"udp"`;
- all lists hold up to 64 entries;
- a site name is not an IP address, `localhost`, `meshtown` or a name below them;
- `(proto, port)` is unique in `ports.published` and `ports.devices` together;
- `(proto, local)` is unique in `ports.opened` and across all the node's towns (see "Several towns on one node").

If you open a `local` port that another town of the node already uses, the node refuses with 422 and the text `local port L is already opened in network "<name>"` (`local UDP port L …` for UDP).

Example: share a DNS server that listens on `127.0.0.1:53`, and open it on another member as `127.0.0.1:2053`:

```json
"ports": {
  "published": [ { "port": 53, "proto": "udp", "name": "dns", "for": "all" } ],
  "opened":    [ { "node": "<full node id>", "port": 53, "proto": "udp", "local": 2053 } ]
}
```

On the other member, `dig @127.0.0.1 -p 2053 example.com` then goes through the network. See [CONFIG-FILE.md](CONFIG-FILE.md) and
[WEB-API-config.md](WEB-API-config.md). There are no command-line flags for ports: use the page or the settings file.

## Site names

A member can share a site name: a host name that the member's computer looks up, with 1 to 16 TCP ports (`ports.sites`). All members of the town see the name and the ports. Only the members that you choose can open the name. The host looks up the name itself, so the name can be a device or a service that only the host can reach.

To share and to use a name, open the Mesh Town page, then "Towns", the town and "Shared ports". The section has two cards for sites:

- "Sites I share": write the site name and 1 to 16 ports (each from 1 to 65535, separated by commas or spaces), choose who can open the site, and click "Share site". "Edit" changes the ports and the members. "Stop sharing" removes the name and closes the open connections at once. Each row shows the last check: "the site answered", "the site did not answer" or "not checked yet". If the name leads to an address that cannot be shared and this computer uses the virtual network mode, turn it off.
- "Sites shared with you": one row for each name of another member. Click "Use" and read the question. After you agree, all programs that use Mesh Town on this device open the name through that member. "Use" replaces the record of the same name at another member. "Stop using" removes only the name of that member. If the member is offline, the site does not open, and the row shows the reason of the last refusal. The mobile app shows this card, but not the card "Sites I share".

You can also edit the lists in the settings file. To use a name of another member, add `{node, name}` to `ports.used_sites`. `node` is the member that hosts the name. The list in a town holds one host for each name, and a name that another town of this node already uses gives 422. After that, a connection that this node makes to the name goes to the host, over the town of the name:

- The node does not use an exit, a direct path or the system resolver for this name.
- If any step fails (the host is offline, the host does not share the name with you, the name leads to a closed address, a timeout), the connection is refused. The snapshot shows the reason of the last refusal in `ports.network_sites[].last_error`.
- The host connects only to addresses that the exit allows for a site, and never to its own addresses. At most 32
  lookups run at one time on one host. A request over this limit is refused as "too many requests at one time".

What cuts a connection:

- If the host closes your access (it removes you from the list of the name, removes the name, or removes you from the
  town), the host cuts the open connection at once.
- If you remove a name from `ports.used_sites`, change its host, or leave the town, open connections stay open until
  one side closes them. New connections follow the new list.
- A town that is stopped keeps its list of used names. A connection to such a name is refused, and the list works again
  when the town starts.

Sites use TCP only:

- A UDP datagram to a used name is dropped. This includes a datagram that a program sends through a SOCKS5 UDP association, and a frame to the UDP gateway of the node. No exit, direct path or resolver sees the name. A browser that tries HTTP/3 for the site then opens a TCP connection.
- The PAC (`/proxy.pac`) sends a used name to the node's proxy, also a short name or a name under `.local`. The PAC does not add a direct fallback for it, also when "Never open sites directly" is off. The name stays in the PAC while its town is stopped.

Limits:

- A program that does not use the proxy or the virtual network mode looks up the name itself. A program with its own DNS, and a program that is not on your list of apps in that mode, do the same.
- When the node is not running, the system and the tunnel service look up the name.
- All nodes check a name from the common list of site checks themselves.
- Connections that were open before you clicked "Use" stay open until a side closes them.
- If the settings file of a town cannot be read, the node does not know the names of that town.
- One bad entry in `ports.used_sites` drops the whole list of the town, and the names then open the usual way. The log and
  the page name the bad entry. Correct it before you save other settings: the next save writes the list without the names.
- A browser that was open when you clicked "Use" can keep the old PAC. If the site does not open, restart the browser.
- In the virtual network mode on Linux, a name under `.local` can stay with the local name search (mDNS) of the system and not reach the node. Then use another name of the device, or open the site through the proxy of the node.
- On Android, the "Private DNS" setting with a provider host name sends each name to that provider, and the node does not see the name. The site then does not open, or opens at the address that the provider gives. Set "Private DNS" to "Automatic" or "Off".
- A computer in your local network, to which you opened your proxy, can also open the site. A `.meshtown` name works in
  the same way.

## Mesh Town page

The Mesh Town page is the node's web interface. [NODE-PAGE.md](NODE-PAGE.md) describes the tabs, signing in, access, password reset, the API and the demo node.

## Reading the output

Every line is `+<seconds>s [tag] text`. The tags:

| Tag | What it is about |
|---|---|
| `[node]` | version, town, what the node listens on, start and stop, the node name and identity (permanent, from the settings file, or temporary, with the reason on a separate line), joining with an invite |
| `[web]` | the Mesh Town page: sign-in addresses (with a temporary token while no password is set), problems with the password file or a temporary token; the permanent token never appears here |
| `[config]` | the settings file: where it was taken from, what is in it, which fields were rejected, what flags override |
| `[invite]` | invites: joining progress ("waiting for network members", the pause between rounds), a refusal with a reason, writing the key to the settings file, addresses from an invite; the invite string itself on the `invite` command |
| `[net]` | the network choice report when it differs from the default (transport, discovery, sync) |
| `[hyper]` | the transport layer: connection closes with a reason, the network-change watcher (network lost or changed, sessions closed and resumed) |
| `[hyperdht]` | discovery on the DHT: records read from it and the number of members found |
| `[cache]` | the saved lists on disk: the address cache and member names (read and write problems), and removal of members not seen for a long time |
| `[auth]` | the handshake with a member by the town secret: success or refusal |
| `[member]` | a verified member appearing or disappearing, with the short id, the member's name in quotes if it sent one, and the member count |
| `[path]` | the chosen connection path to a member and the round-trip time |
| `[gossip]` | the group channel between members: inviting members to it, re-invites |
| `[probe]` | the speed probe to a member: size, path, outcome |
| `[docs]` | the shared town document (checks, exit flag, country, program version): syncing with members, writing the node's own name |
| `[geo]` | detecting the node's own country (postponed when there is no network, or failed) |
| `[domains]` | local list edits (the `--site` flag, console) and the output of `domains list` |
| `[check]` | the result of checking one domain, the node's own or another member's; `check` command errors |
| `[checks]` | a summary of checks, the schedule state, problems reading the domain list or results |
| `[console]` | errors parsing stdin commands; stdin closed (commands unavailable) |
| `[socks]` | the SOCKS5 server: listen address, connection errors, and each served request's result (path, outcome, bytes both ways, time) |
| `[http]` | the proxy's HTTP side (and the PAC file it serves): request results and rejected requests |
| `[route]` | the chosen path for a domain: itself, a member, or a refusal with a reason |
| `[exit]` | working as an exit: whose requests were accepted and how they ended |
| `[get]` | the `get` command result |
| `[port]` | port forwarding between members (`ports.published` and opened local ports): opened, closed, failed, UDP sessions |
| `[host]` | towns on this node: adding and removing a town slot |
| `[access]` | the member and admin records of a town: load and save problems |
| `[idle]` | a member that went idle or stopped being idle |
| `[tunnel]` | the virtual network mode |
| `[shadowsocks]` | the server of "Phone access" |
| `[log]` | a member that reads this device's log |
| `[guard]` | the memory and stall watchdog: a periodic summary, a heap profile, a stall or exit report |
| `[tray]` | the tray app: node start and stop, errors |
