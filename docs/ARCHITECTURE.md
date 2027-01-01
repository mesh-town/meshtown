# Mesh Town architecture

## Repository map

Paths start at the repository root. A path that ends in `/` is a directory. The folders of the core are in
"Module map" below.

| Path | What it contains |
|---|---|
| `core/` | the crate `meshtown-core`, without a `src/` folder: the library `core/lib.rs` and the `meshtown` binary (`core/cli/main.rs`). It is the node itself |
| `core/web_gui/` | the Mesh Town page: HTTP server and API in Rust, the page in `ui/` (see `core/web_gui/ui/README.md`), browser tests in `e2e/` |
| `core/tray/` | tray code that the platform crates use (feature `gui`). It is not the page |
| `core/tests/`, `core/examples/` | integration tests; examples (`web_demo` is a demo node with fake data for the page) |
| `window/` | the crate `meshtown-window`: the native window with the node page (see `window/README.md`) |
| `platforms/linux/`, `platforms/macos/`, `platforms/windows/` | the crates `meshtown-<os>`: tray (`gui/`), desktop binary (`cli/`), packaging (`build/`), the `Makefile` of the platform |
| `platforms/android/` | the Android app (Gradle, `gui/`) and the build of the node as a native library (`build/`). It is not a workspace member |
| `third_party/` | patched copies of two crates.io crates, outside the workspace (see `third_party/README.md`) |
| `scripts/` | repository tools: release, test battery, checks (see `scripts/README.md`) |
| `docs/` | documents for users (`USAGE`, `INSTALL`, `LIMITATIONS`, `MIKROTIK`, `NODE-PAGE`, `PHONE-ACCESS`), for the API (`WEB-API*`, `CONFIG-FILE`), for contributors (this file, `BUILDING`, `TUNNEL-*`); release notes in `releases/` |
| `.github/workflows/` | CI (`ci.yml`), release (`release.yml`), publication of a finished release (`dist-from-release.yml`) and builds for each system. A separate job signs the APK |
| `Makefile`, `Cargo.toml`, `clippy.toml` | project commands (`make` prints the list), the workspace, `clippy` limits and banned calls |
| `dist/` | build output. It is not in the repository |

## Where to start

- To use Mesh Town: `README.md` ("Install", "Quick start"), then `docs/USAGE.md`.
- To change the code: `CONTRIBUTING.md`, then `docs/BUILDING.md`, then this file ("Module map", "Crates"). Run
  `make` to see the commands and `make check` before a pull request.
- To find code fast: the header comment of `core/lib.rs`, then "Module map", then the header of the `mod.rs` in the
  folder you need. `clippy.toml` lists the calls that the project bans and gives the reason for each.

## What this is

A town is a private group of computers. Only its members can reach each other. In the API and the settings
file, a town is called `network`. In the CLI, it is called `town`. A node is one running Mesh Town program on one computer. A node that has a town key
works in five steps:

1. **Discovery.** It finds other nodes with the same key through a record in the public DHT (HyperDHT). A DHT is a
   table that many computers on the internet store together.
2. **Handshake.** It uses a secret to check that the other node knows the same key.
3. **Transport.** It keeps a connection over the `hyper` transport. This transport is an adapter to the townjump
   library. The library uses hole punching to open a direct path through a NAT. A NAT is a router function that hides
   computers' private addresses.
4. **Relay fallback.** If a direct connection fails, the node connects through a relay. Another member of the same
   town runs the relay (see "Relay"). If the direct path is not open after 2 seconds, the node starts the path
   through a relay and continues to look for a direct path. If the node has a random NAT, it starts the path
   through a relay at once. It does the same for a member with a random NAT, unless the node is reachable from
   outside.
5. **Shared state.** The nodes share a topic (a member list that each node passes on to its neighbors) and a replica, a
   copy of signed records that every node keeps (domain list, check results, shared ports).

Once per interval, a volume probe runs over a connection. It sends 16 KiB or 256 KiB, and also 1 MiB to a chosen
exit. The probe shows whether the transport can pass data through the local network where it runs.

### Relay

A relay connects only members of its own town. The receiving side sees that a relay carries the session, but not which
member runs it. It reports `relay`.

- A member serves as a relay unless it is behind a NAT that gives each connection a different external port. The
  node reads the NAT type from the transport library's reachability report.
- The member advertises its relay key as the record `relay/v1` in the town's replica. A member with a public
  address writes 38 bytes, the key followed by the address. A member behind a NAT with stable ports writes only the
  32-byte key. Other members dial it by key through the DHT with hole punching. Older readers ignore the tail.
- The node tries candidates with an address first. The node closes a relay that is unfit and tries it again after
  600 s.
- A relay waits 75 s for a silent client, because a phone can fall asleep without a notice.
- A public member that later moves behind a NAT keeps its old address in the record until restart.
- The default value of `net.relay` is `network`. The value `off` stops the node from using relays and from serving as
  a relay.

The transport has a small interface (`core/transport/net/`). The interface defines a node identifier, a peer address
with hints, services that a stream label identifies, and discovery sources. The tests use an in-memory implementation
(`core/transport/net/mem/`).

## Services

Each service is a stream label (`core/transport/net/service.rs`):

| Service | Purpose |
|---|---|
| `meshtown/auth/1` | handshake on the town secret (open to everyone) |
| `meshtown/invite/1` | issuing and using an invite (open to everyone) |
| `meshtown/sync/1` | topic membership, passed on from node to node (members only) |
| `meshtown/replica/1` | reconciling the record replica: comparing entries and copying the missing ones (members only) |
| `meshtown/exit/1` | exit protocol: opening a connection to a domain. An exit is a node that opens sites on behalf of other members (members only) |
| `meshtown/port/1` | opening a connection to a shared TCP or UDP port, or to a shared site name (members only) |
| `meshtown/log/1` | reading the log of a node; the node gives it only to the members that it chose (members only) |

"Members only" means that the other node has a live connection that passed `meshtown/auth/1`
(`core/node/start/transports_hyper.rs`).

## Module map

Paths start at the repository root. A path that ends in `/` is a directory.

| Path | What the program does with it |
|---|---|
| `core/transport/net/` | transport interface, services, stack facade, discovery multiplexer, in-memory implementation |
| `core/transport/net_hyper/` | the `hyper` transport on townjump (feature `net-hyper`) |
| `core/transport/net_hyperdht/` | the `hyperdht` discovery source: joining the DHT, publishing and reading the record |
| `core/transport/net_mainline/record.rs` | record format and encryption (member list); no networking |
| `core/transport/net/idle.rs` | idle mode: the switch, the common 20 s beat and the link keepalive timer |
| `core/transport/net/sleep_clock.rs` | a clock that goes on while the device is asleep |
| `core/transport/transfer_probe.rs` | volume probe over an established connection |
| `core/transport/peers_cache.rs` | cache of the two recent addresses of each peer |
| `core/transport/recent_addrs.rs` | which two recent addresses of a peer are kept, in the cache file and for a direct dial |
| `core/members/network_key.rs` | town key from a label and a random part (normalization, SHA-256), derived subkeys; recognizes an older-format key and refuses it |
| `core/members/network_key/managed.rs` | the key that carries the town creator's node id, its text forms |
| `core/members/access/authority.rs` | records of power: what an admission, a grant, a revocation or a closing says |
| `core/members/access/managed/` | the tally of a town with admins: roles, exclusions, closing the town |
| `core/members/access/abilities.rs` | what this node may do in its town (flags for the Mesh Town page and the tray) |
| `core/members/words.rs`, `core/members/wordlist/` | EFF word list, word pool, the random part of the key and its validation |
| `core/members/handshake.rs` | handshake with the town secret |
| `core/members/membership.rs` | member bookkeeping and topic events |
| `core/members/access/` | access rules for each member |
| `core/members/sync/flood/` | topic membership, passed on from node to node over `meshtown/sync/1` |
| `core/members/sync/replica/` | record replica: entries, signatures, reconciliation over `meshtown/replica/1`, replica file |
| `core/node/` | node assembly from all modules (`start/`), the main loop, process host (`host/`), output |
| `core/node/peer_path.rs` | another node's connection path and watching for its changes |
| `core/node/output.rs` | single formatted output to stdout |
| `core/proxy/` | SOCKS5 server (a local proxy that programs use to open connections), connection over the chosen path, console commands, route choice (`route.rs`) |
| `core/proxy/domains.rs`, `core/proxy/domains/` | the domain list in the replica |
| `core/exit/` | exit protocol `meshtown/exit/1`: both sides and byte splicing |
| `core/member_log/` | the log of a node for chosen members: `meshtown/log/1`, the serving and the reading side |
| `core/exit/internal_net/` | the exit list of internal sites and address ranges (`exit.internal_net`) |
| `core/tunnel/` | virtual network mode: TUN device, tunnel service, app list, protection while stopped |
| `core/ports_sharing/` | sharing own TCP and UDP ports and opening ports that other members share: `meshtown/port/1`, `port/tcp/` records; `sites/` — names that the node shares: `site/` records |
| `core/site_checks/` | reachability checks: `http_min.rs` (minimal HTTP/1.1 client), `doh/` (own resolver for DNS over HTTPS), `reachability/`, `checks/` (records in the replica, schedule), `geoip/` |
| `core/autostart/` | start at login: the entry that launches the tray app, registered by the platform crate |
| `core/http_url/` | small URL front end: relay address normalization and the host of a typed domain |
| `core/iface_bind/` | binding outgoing sockets to a named network interface |
| `core/shadowsocks/` | phone access without the app: a Shadowsocks 2022 server with one key for each phone, which leads into the local SOCKS5 proxy (off by default) |
| `core/embed.rs` | runs the node inside a host program that owns the process, such as an app shell |
| `core/config/config_file/` | settings file: reading, writing, merging with flags, node secret |
| `core/invite/` | invite string: building, parsing, issuing and using |
| `core/cli/` | command-line parsing and subcommands (`run`, `join`, `town`, `member`, …), node console |
| `core/web_gui/` | the node's Mesh Town page (`ui/`, Vue) and its HTTP API |
| `core/tray/` | tray support code that the platform crates use (feature `gui`) |
| `platforms/<os>/` | the desktop app of one operating system: tray, packaging (see "Crates") |

## Crates

The Cargo workspace (root `Cargo.toml`) has five members:

- `core/` — package `meshtown-core`: library (`core/lib.rs`) and the `meshtown` binary (`core/cli/main.rs`). It is the
  node itself. The binary has no tray icon. The tray code is in `platforms/<os>/gui/`.
- `window/` — package `meshtown-window`: the native window with the node page. The tray starts it.
- `platforms/linux/`, `platforms/macos/`, `platforms/windows/` — packages `meshtown-linux`, `meshtown-macos`,
  `meshtown-windows`. Each is a library (`gui/lib.rs`, the tray) plus the desktop binary (`cli/main.rs`) with the same
  name as the package. Each depends on `meshtown-core` with the `gui` feature, under `cfg(target_os = …)`.

`default-members = ["core"]`: `cargo build` without `-p` builds the `meshtown` node binary, which has no tray icon.
The `gui` feature of the core (tray support code, `gui = ["dep:tray-icon"]`) is on by default
(`default = ["gui", "net-hyper", "tunnel"]`). The `tunnel` feature builds the virtual network helper. To build the
core without the tray, use `--no-default-features --features net-hyper,tunnel`. To build a platform app, use
`-p meshtown-<os>`. The manifests set the crate roots with `path`, not by directory convention.

Android is a Gradle application (`platforms/android/gui/`). It is not a workspace member. The script
`platforms/android/build/build.sh` builds the `meshtown` binary, packed as `libmeshtown.so`, and the `tun2proxy`
library for it.

## Core and platform boundary

- The core does not depend on anything in `platforms/`: no `path` dependency into that tree, and no `include_*!` or
  `#[path]` in `core/` that leaves `core/`.
- A platform crate depends only on `meshtown-core` among the workspace packages, through its public API (third-party
  crates are fine).
- A platform's scripts and `Makefile`s stay inside its directory. There are four exceptions. The first is the path
  dependency on `core/` (only in the platform's `Cargo.toml`). The others are `scripts/release/lib.sh`,
  `scripts/release/dist/` and the workspace root. The workspace root is the directory where `cargo` runs (root
  `Cargo.toml` and `Cargo.lock`, `.tmp/`, `target/`, `dist/`).
- The core may contain operating-system code when a node without a tray needs it (console, file limits, signals). The
  platform contains the tray, the GUI windows and the packaging.

`make boundary` (`scripts/checks/check_boundary.py`) checks these rules in two ways. It reads the manifests
(`cargo metadata`). It also reads the text of files: only `*.rs` and the manifest in `core/`, every text file in
`platforms/` (sources, `Makefile`s, scripts, `.md`). It is part of `make check` and runs in CI. The check reports the
file and the line of each path that leaves the platform directory.

## How the node works (`node::start_node`)

`start_node` (`core/node/start/`) runs four phases and returns a `RunningNode`:

1. **boot**
   - If the proxy is on, the node takes the SOCKS5 port on the configured address. If another program already
     uses the port, the start stops.
   - The node reads the node secret from the settings file. If the file is missing or unusable, the node makes a
     new key for this run. The log says that the identity is temporary and gives the reason.
   - The node starts the transports and chooses the node name.
   - The node prints the `[node]` lines. They show the version, the town, the mode, the listen addresses, the name
     and the identity state.
2. **network** — builds:
   - the sync pieces (topic membership and the record replica);
   - the network stack with the service handlers (see "Services");
   - the member context: handshake secret, member counter, event channel, volume probe settings, and the own name of
     the node that goes to the other node in the handshake;
   - the discovery sources: `invite`, `cache` (last seen addresses) and `hyperdht` (the DHT record).

   Addresses that any source finds go to the main loop through one channel.
3. **serving** — the domain list, the checks, the path choice and the SOCKS5 server.
4. **entry** — subscribes to the topic and starts the main loop. The node derives the topic identifier from the town
   key.

A phase error closes the network stack. The node returns the error without change.

The `hyperdht` source periodically publishes the node's key into a shared roster record. It also reads the keys
of the other nodes from that record (see "Protocols"). When the node knows these keys, it finds the other
nodes' addresses through the transport.

The main loop (`run_node_loop`, `core/node/event_loop.rs`):

- For each found address, it dials a connection and runs the handshake as the initiator.
- After a failed dial, it waits before the next attempt. The pause doubles up to 60 s. After four failures it
  is 10 minutes. While no member is linked, a member that answered keeps the 60 s cap,
  until three dials in a row get no answer from it.
- For each `Up`/`Down` member event, it prints a member line and updates the topic.
- Every 30 s it broadcasts a message to the topic.
- Every 60 s it prints a `[status]` line (members, topic neighbors, domains, checks, process memory). A topic neighbor
  is a node that this node keeps a direct gossip link to.
- A slower timer prunes stale nodes.

To stop the process, one signal task per process (`core/node/host/signal.rs`) waits for Ctrl-C or SIGTERM. The task
prints a line about the signal and stops every town of the host. Each node closes its network stack and prints
"stopped".

### Idle mode

A node can be idle, for example when a phone app is not in use. The program that embeds the node turns the mode on
(`core/transport/net/idle.rs`).

- An idle node sends its keepalives only on a common beat of 20 s. This lets the radio wake once for all links.
- The timer of the beat stops while the device is asleep. The program tells the node about each wake (`IdleSwitch::wake`).
  If the last beat was 20 s ago or more, the node beats at once. The clock in `core/transport/net/sleep_clock.rs` counts the
  time of the sleep.
- The other side of the link stops its own keepalives. A link with an idle node can stay silent for 75 s.
- A node built for iOS can fall asleep without a notice. Links to it also get the 75 s limit.
- The volume probe skips links with an idle node.

The process host (`core/node/host/`) keeps a map of towns by town number (the town's number in the list of this node).
Each entry holds the node controller, the config state of the Mesh Town page and the task that runs the node cycle.
The page and the signal reach the nodes only through that map.

A replica of signed entries (`core/members/sync/replica/`) stores the shared records: site check results, shared ports
and the domain list. The replica is this node's copy of the town's shared document.

- The node derives the replica identifier and the topic from the town key.
- After the handshake, members reconcile the replica over `meshtown/replica/1`. When a new member joins, the node
  starts to reconcile with it.
- Each side first sends a summary with one line for each author. A summary that does not fit one frame goes in
  parts. A node of an earlier version cannot read the parts and closes that reconciliation.
- Topic membership spreads from node to node over `meshtown/sync/1`.
- An entry's author is the node key, and every entry carries the author's signature.
- If the node has a settings file, it stores the replica in the `replica/` directory next to `docs-store/`: in
  `domains.bin`, or in `<name>-<10 hex>.bin` for other towns (`core/members/sync/replica/file.rs`). Otherwise it keeps
  the replica in memory.

## Town key from a label and a random part

A town key for a human looks like this: `label--word-word-group`, for example
`our-gaming-room--finch-unwary-k7m2q9x4rb8vhn3tz01g5`. The program splits the string at the **first** `--`. The label is
on the left. The random part is on the right. The label is not part of the key. It is a caption that helps a person to
distinguish their towns. A typo in the label does not change the town. The random part can also be entered without a
label.

Before parsing, both the label and the random part go through the common normalization:

1. Unicode NFKC.
2. Lowercase.
3. Spaces and `_` become a hyphen.
4. Everything except letters, digits and hyphens is dropped.
5. Consecutive hyphens collapse into one.
6. Hyphens at the edges are trimmed.

Normalization is idempotent: a second run changes nothing. NFKC first **expands** some characters, and only after that
the filter runs. For example, `№` gives `No`, and `½` gives `1⁄2`, which is `12` after the filter.

The random part has three elements, joined by hyphens:

- Two different words from a pool of 7,772 EFF list words. The list has 7,776 words. The pool leaves out four words
  with a hyphen inside, because joining with hyphens would be ambiguous.
- A group of 21 characters of the Crockford base32 alphabet `0123456789abcdefghjkmnpqrstvwxyz`: digits and letters
  except `i`, `l`, `o` and `u`.

The random part has 130.8 bits of entropy (a measure of how hard the key is to guess). Two different words out of 7,772
give log2(7772 × 7771) = 25.848 bits. 21 characters of a 32-character alphabet give exactly 105 bits.

When the program reads the random part, it treats the letters `o` and `O` as the digit `0`, and it treats `i`, `I`, `l`
and `L` as the digit `1`. A person can copy a key from a screen and mistake a letter for a digit. The key still opens
the **same** town, not another one.

The design uses Crockford base32 and not the RFC 4648 alphabet `a-z2-7`. Crockford leaves out letters that look like
digits. The mapping on reading handles the rest.

The program derives the key from the random part with a fast hash:
```
key = SHA-256( CTX_TAIL_SALT ‖ 0x0A ‖ normalized_random_part )   // 32 bytes
CTX_TAIL_SALT = "meshtown network key tail v1"
```
The program does not use Argon2id. The program, not a human, sets the entropy, and the entropy is exactly 130.8 bits.
An attacker cannot guess the key by brute force, so a slow key derivation function gives no benefit. The known-answer
test `key_from_tail_known_answer` checks the key for a fixed input.

The program also accepts the machine form `mesh2-…`. The commands `meshtown town create --key-only --raw` and
`meshtown town key --raw` print it.

The program does not accept a key in the older format (`mesh1-…`, or three words with a group). The parser recognizes
the key and answers that it comes from an older version. The answer also says that an admin has to send a new invite.
The parser refuses an older-format invite in the same way.

## Town administration

Every town has admins. A town's key comes from a random part and its creator's node id (`root`), so another
creator gives another town. The human form is `label--word-word-group-<root>`, the machine form `mesh2-…`. An invite is
a version 4 invite: it carries the root next to the label and the addresses (`core/invite/parse.rs`).

The creator is the root and, at first, the only admin. The Mesh Town page advises you to make a second member an admin.
Then an admin can still manage the town if the creator loses the computer.

- The set of admitted nodes starts at the root.
- Any admin's admission record counts (except a witness's).
- One admin decides on removing a node.
- The root stays an admin until it leaves the town. Nobody can remove the root or take the role away.

The signed record of the town stores the roles as power records (`Grant`, `Revoke`, `Close`), next to the admissions.

- The tally (`core/members/access/managed/`) replays the power records in order. A record counts if its author is an
  admin at that moment. An exclusion voids all the excluded node's earlier records.
- The last admin cannot give up the admin role (`last_admin`).
- An admin writes `Close`. This record ends the town for everyone. Members that see it leave the town automatically.
- `access::abilities` derives the flags `can_invite`, `can_remove`, `can_set_admins`, `can_delete_network` and
  `can_leave` from the published verdicts. The page and the tray hide each control whose flag is off.
- The actions check the same rules again (`access::actions`). If the page is out of date, the action returns HTTP 409
  and changes nothing.

An admin that you do not trust:

- Remove that admin on the creator's computer. The removal is then complete at once.
- If another admin does it, keep the creator's node online together with one more member. The creator's node confirms the
  change after about 10 minutes. Then the creator checks the member list and the admins.
- After you remove an admin that you do not trust, give the role back to the admins that lost it.
- After you give a member the role back, a later removal of that admin does not remove the members that it let in. Check the
  member list and the admins.

A town trusts its creator for as long as the town exists, even after the creator leaves. If you stop trusting the creator,
create a new town.

## Protocols

- **Town key** (`core/members/network_key.rs`): the human form is `label--word-word-group-<root>` (the label does not
  affect the key), the machine form is `mesh2-…`, both with the creator's node id. All other keys are subkeys that
  `blake3::derive_key` derives with different contexts.
- **DHT record** (format in `core/transport/net_mainline/record.rs`, publishing and reading in
  `core/transport/net_hyperdht/`): a mutable record whose signing key and salt come from subkeys. The value is
  `nonce(12) ‖ ChaCha20-Poly1305(postcard(Roster))`, ≤ 990 bytes. The roster holds node keys (up to 16 entries).
  An entry expires after 15 minutes. A new `seq` (sequence number) is always greater than the previous one.
- **Handshake** (`core/members/handshake.rs`): one bidirectional stream, a 10 s timeout for all steps, node ids from TLS
  (`remote_id()`/`ctx.me`). A is the initiator and B is the responder:
  1. A→B: `nonce_a` (32 bytes).
  2. B→A: `nonce_b` (32) ‖ `responder_tag` (32).
  3. A checks the tag; if it does not match → `close(401, "bad secret")`. Otherwise A→B: `initiator_tag` (32).
  4. B checks; if it does not match → `close(401)`. Otherwise `members.add_verified_conn(A)`, B→A: byte `1`.
  5. A waits for byte `1`, then `members.add_verified_conn(B)`. Timeout → `close(408)`.

Before step 1, each side refuses a node that its member list does not let in (`close` with code 403).

After the tag, the initiator sends a name frame (2 bytes of length and the name in UTF-8) and a features byte. The
responder sends the same after the "accepted" byte. Bit `0x01` of the features byte says that the node knows the
idle mode. Bit `0x02` says that the node can fall asleep without a notice.

The protocol number does not change. An old version does not send or read the name frame, so the node of an old
version has no name. A new version reads this tail to the end of the stream, up to 1024 bytes, within the same
timeout. A read error means "no name". It is not a failure.

### `meshtown/exit/1`

A request to open a connection to a domain. Request frame: version (1 byte, value 1), name length (1 byte), domain
name, port (2 bytes, most significant first). Reply: version (1 byte) and code (1 byte), then the connection bytes
unchanged.

Codes:

- 0 — opened.
- 1 — the domain is not in the shared list (the exit never sends it; the requesting side still prints its text).
- 2 — the exit could not get an IP address for the domain.
- 3 — the connection did not open.
- 4 — port not allowed (the exit never sends it; the requesting side prints its text).
- 5 — the node does not work as an exit for you.
- 6 — the request could not be parsed.
- 7 — the exit does not allow this IP address (private network, loopback, link-local, multicast, service, or the
  address of the exit's computer, the public IPv4 address of the exit, or a mesh name `*.meshtown`; `EXIT_CODE_ADDRESS_FORBIDDEN`, `core/exit/frame.rs`). The list `exit.internal_net` lets the exit open the listed internal sites and address ranges.
- 8 — the interface the exit is bound to (`exit.interface`) is missing, down or cannot be bound
  (`EXIT_CODE_INTERFACE_DOWN`).

A code is the final answer: the client does not try other exits.

Request frame, 4 + N bytes:

| Offset | Length | Field | Value |
|---|---|---|---|
| 0 | 1 | version | 1 (`EXIT_PROTOCOL_VERSION`) |
| 1 | 1 | name length | 1…255 |
| 2 | N | domain name | ASCII, lowercased |
| 2 + N | 2 | port | most significant byte first, any |

Reply, 2 bytes:

| Offset | Length | Field |
|---|---|---|
| 0 | 1 | version, 1 |
| 1 | 1 | code |

Busy reply, 1 byte: the version byte, then the exit closes the stream for writing. The exit has no free stream place
(`exit.max_streams` or the memory guard). A stream takes a place before the exit reads its request. Clients older than
this reply see a request without an answer and try the next exit. When four fifths of the places or of the memory
limit are taken, each member gets a share of the places.

The exit checks a request in five steps: permission (whether the requester is a member), a free place, the request
frame, the domain's IP address, the connection. The whole frame must arrive in 5 seconds. Else the reply is code 6.
The exit serves any domain on any port. The exit owner controls `exit.enabled`, `exit.interface`, `exit.max_streams`
and `exit.internal_net`. The frame has no personal data: no client string, no request path. The exit sees only the
domain name and the port.

The target `240.0.0.1:7300` is not a real address. It selects the UDP gateway: the stream carries UDP datagrams.

The requesting side chooses the path (`route::choose_route`, `core/proxy/route.rs`). The choice does not depend on the
request's domain, and one choice covers the whole connection. The config field `route.exits` sets the candidates:
the order of the nodes is their priority, and the default is an empty list. `PUT /api/config` changes the list while
the node runs. The path choice works as follows:

- If the list is empty, the node connects directly, without an exit.
- If the list is not empty, the node tries the candidates in list order. A candidate must be another node, must be
  online and must have the flag "works as an exit" (`node_state::read_exit_flags`).
- If the stream to a candidate does not open (a transport error), the node tries the next candidate in the list. Any
  reply code that the node receives is final. For the UDP gateway, the node also tries the next candidate if an exit
  refuses the gateway.
- If no candidate is suitable and `socks.strict` is on, the node refuses the connection. Otherwise it connects directly.

The node closes open connections that use an exit not in the `route.exits` list. It does not close direct connections.

### `meshtown/port/1`

A request to open a connection to a port or to a site name that a node shares. The node replies with a code. Then the
connection bytes follow, and `exit::splice` splices them. The first byte of the request is its version. The version
sets the kind of the request:

| Version | Frame | Request |
|---|---|---|
| 1 (`PORT_FRAME_VERSION`) | 3 bytes: version, port | a TCP port |
| 2 (`PORT_FRAME_VERSION_PROTO`) | 4 bytes: version, protocol, port | a port with its protocol |
| 3 (`PORT_FRAME_VERSION_SITE`) | 4 bytes and the name: version, port, name length, name | a TCP port of a site name |

The port is 2 bytes, most significant byte first, 1…65535. The protocol byte is 0 for TCP and 1 for UDP. The name
length is 1 byte, 1…253. The name follows in lower case ASCII and the length must equal its byte count. The node
refuses a frame with port 0, a wrong length, or a name that the site rules do not allow (an IP address, `localhost`,
`meshtown`, a name below them). A node of an old version does not know versions 2 and 3 and refuses them.

The target of a request is the target of the shared row:

- For versions 1 and 2, it is the node's own loopback address (`127.0.0.1`, then `[::1]`), or the private IPv4 address
  of a device for a `ports.devices` row.
- For version 3, the node looks up the name itself and tries the addresses of the answer in order. It connects to a
  private IPv4 address or to any address that the exit does not close (`core/exit/outbound/address_guard.rs`), and
  never to an address of the node itself. It skips an address in the closed ranges (loopback, link-local and the like).

The lookup and the connections have one deadline of 8 seconds (3 seconds for one address, except the last). The node
makes up to 32 lookups at one time, and a request over this limit gets code 7.

Reply, 2 bytes: version (1) and code. Codes:

- 0 — connection opened.
- 1 — the port or the name is not shared.
- 3 — the port does not respond, or the name has no address that answers.
- 5 — access is not allowed for the requester: it is not a member, or it is not in the list of the row.
- 6 — the request could not be parsed.
- 7 — the node serves too many requests at one time already. The node has no free place for a TCP connection, for
  a UDP session or for a name lookup.
- Any other code (including 2 and 4) is an "unknown code". The requester treats it as a refusal.

The node that shares checks in this order: frame parsing (the whole frame has one deadline of 5 seconds) →
permission (whether the requester is a member) → the row and its list → a free place → for a site, the lookup of
the name → the connection.

A node serves up to 512 TCP connections and 256 UDP sessions to shared ports and sites, for all its networks
together (`core/ports_sharing/places.rs`). When four fifths of the places of one kind are taken, the members share
them by the same rules as the places of an exit: one member cannot take all of them. A place is held until the
connection or the session ends.

A name that is not in the table is never looked up. While the connection is open, the node watches the
member list and the row. If the requester loses access or the row is removed, the node closes the connection.

The requester of a site name has the list `ports.used_sites`: pairs of a name and the node that hosts it. When a
connection asks for a name on the list, the requester sends one version 3 request to that node, over the members and
the link pool of the network where the name is used. If any step fails (the host is offline, a refusal, a timeout), the
requester refuses the connection. It does not use an exit, a direct path or DNS for such a name. A name that is used in
two networks is refused too.

### `meshtown/log/1`

A request for the report of a node: the same text that `GET /api/support-report` gives, with the keys, invites and the
page token masked. The setting `log.readers` of the node names the members who may read it. It is not set by default.

The request is 1 byte: version (1). The node waits 5 seconds for it. The reply is 2 bytes: version (1) and code. After
code 0, the text follows and the stream ends. The last line of a complete text is `== End of report ==`. A text
without this line is cut. Codes:

- 0 — the log follows.
- 1 — not open: the requester is not a member or `log.readers` does not name it.
- 3 — the node has no log to give.
- 6 — the request could not be parsed.
- 7 — the node already sends its log to another requester. One transfer runs at a time.

The node checks in this order: request → permission → free place. It stops a transfer when the requester is excluded
or `log.readers` no longer names it, and when a write does not complete in 30 seconds.

## Other protocols

- **Threat model** — see the section below.
- **Volume probe** (`core/transport/transfer_probe.rs`): a bidirectional stream, `u32 LE length ‖ zeros`, the reply is
  the same 4 bytes.

### Replica keys

| Key | Value | Meaning |
|---|---|---|
| `list/<domain>/` | `v1` | the domain is in the list (the author's record) |
| `list/<domain>/` | empty (tombstone) | the author removed the domain |
| `port/tcp/<port>/` | postcard `PortRecord { v, name, audience }`: `v` — 1 byte (1); `name` — varint length and UTF-8; `audience` — varint of the variant (0 = everyone, 1 = list: varint number of keys and 32 bytes each) | the author shares their port; example "web"/everyone — `01 03 77 65 62 00` |
| `port/tcp/<port>/` | empty (tombstone) | the author stopped sharing the port |
| `site/<name>/` | postcard `SiteRecord { v, ports, audience }`: `v` — 1 byte (1); `ports` — varint count (1 to 16) and a varint per port; `audience` as above | the author shares a site name; a node that does not know the key family never scans it |
| `site/<name>/` | empty (tombstone) | the author stopped sharing the site |
| `port/udp/<port>/` | the same `PortRecord` | the author shares their UDP port |
| `port/udp/<port>/` | empty (tombstone) | the author stopped sharing the UDP port |
| `node/exit/` | `on`, or a tombstone | the author works as an exit |
| `node/name/` | the name in UTF-8 | the node name of the author |
| `node/version/` | the version text | the program version of the author |
| `chk/<domain>/` | postcard `CheckRecord` | the author's result of a site check |
| `acl/…` | a version byte and postcard | admissions, exclusions, admin roles and the closing of the town |
| `acl/freeze/<key>/<part>` | a version byte and postcard | the decisions of the former admin `<key>`, written by the creator of the town; up to 32 parts, numbered from 0 |
| `relay/v1` | relay key, with an address for a public member | the author serves as a relay (see "Relay") |

## Threat model

### Outsider without the key

An outsider who does not know the town key sees in the DHT only the public signing key, the salt and the record
ciphertext. From them the outsider cannot get the record key, the handshake key, or the topic identifier
(`blake3::derive_key` is irreversible, and the contexts of all subkeys differ).

- They cannot forge a record without the signing key.
- They cannot pass the handshake without the handshake key. The tags depend on both sides' fresh nonces and on
  both node identifiers from TLS. An attacker gains nothing by replaying an intercepted exchange.

### Outsider with a node identifier

An outsider who learned a node's identifier (for example, from intercepted traffic) can open a connection to it.
Only the `auth` and `invite` services answer the outsider. Every other service refuses a node that has not passed the
handshake. The `auth` service refuses a node that is not on the member list. The outsider does not know the topic
identifier.

### Guessed random part

A person who guesses the random part can find the town's records in the DHT, read the node ids in them and write wrong
records there. Members refuse that person's node before the handshake. That person is not a member until an admin adds the
node to the member list.

The key derivation salt is the same for the whole application. An outsider can therefore compute the keys for a list of
candidates one time. The outsider can then compare them with all the records in the public DHT at the same time. The
salt does not need protection against guessing. The program issues the random part. An attacker cannot brute-force its
130.8 bits. It is not a human's password, which can be weak. It has a fixed length of random words and characters. A
slow key derivation function (Argon2id) would slow down a guessing attack that does not exist. It would also cost
memory and time on every start.

### Shared records

Nodes exchange the shared records only with members. Every member can write records.

- The replica service answers only a node that is on the member list and has passed the handshake. The town key alone is
  not enough: members refuse a node that is not on the list. The node derives the replica identifier from the town key.
- When an admin removes a member, the nodes close the links that carry the records to that member.
- Each record has the signature of its author. A node also stores records of authors that are not on its list, up to the
  limits in "Limitations". Records about members and roles count only under the rules of "Town administration".
- Any member can remove any domain. The writing nodes' timestamps decide the edit order.
- A record value has no domain, no addresses and no node identifier. The domain is in the record key. The node gives
  keys only to members that pass the handshake.
- A check record that an outsider obtains shows only "a domain at a node in a class".

### Reachability checks

A reachability check must not use the node's TUN adapter. The TUN adapter is a virtual network adapter of the
operating system. In virtual network mode, it sends this computer's traffic to the exit. If the check used it,
the check would measure the exit and not this computer. The node prevents this in three ways:

- It never calls the system resolver. It sets the DoH server by IP address and takes the domain's IP address from
  the DoH reply.
- It rejects a reply from the fake-ip pool (198.18.0.0/15).
- It opens its sockets itself and binds them to a named interface. When the resolver has an interface set, the check
  binds its sockets to it, so the check measures this computer and not the exit.

The module `core/iface_bind/` does the binding. It uses `SO_BINDTODEVICE` on Linux and Android, `IP_BOUND_IF` on macOS
and `IP_UNICAST_IF` on Windows. On other systems, it reports `Unsupported`. The caller treats this as a refusal and
does not use the default route.

The TCP connection of a check opens in one place: `connect_tcp` in `core/site_checks/reachability/probe.rs`. It calls
`connect_tcp` of `core/iface_bind/`. The DoH resolver binds its own TCP and UDP sockets in the same way.

## Limitations

- One DHT record holds up to 16 member keys. After that, the record drops the oldest keys.
- Relay needs a member that can serve it: any member except one behind a NAT with random port mapping. A relay starts a
  short time after the node starts, when the node knows its NAT type. A town where every node is behind a NAT with
  random port mapping has no relay.
- Node names are not unique.
- An invite works one time and for one day. The first person who presents it joins. Send an invite to one person in a
  private message. A used invite stays used when the admin who let the person in loses the role.
- If two admins have no connection with each other, each of them can let in one node with the same invite.
- If many newcomers come at the same time, a node can answer that it is busy. The newcomer then tries again.
- A node serves as a relay for others only after it has counted the member list for the first time.
- If a node has no settings file (`--no-config`), it keeps the domain list in memory. All members lose the list when
  every node of the town restarts.
- The record author is the node key. If the node reads the key from the settings file, the author stays the same across
  runs. With `--no-config`, the author is new on every run. The records of past runs stay under the old authors.
- A node does not limit its own records. It limits the records that it receives from other nodes: 8 MiB for one
  author, where each record also costs 256 bytes. Authors that are not on the member list share a reserve of 256
  authors and 1 MiB. A record that does not make its author larger is always accepted.
- A new node does not know the member list yet. While the list does not count it as a member, its reserve is
  10,000 authors and 16 MiB.
- The node does not apply these limits to the records in its file.
- A deleted domain stays in the replica as an empty record (a tombstone). The node does not remove it.
- Out of scope: a relay run by a non-member.
- The DNS query identifier is zero. This is acceptable for the ISP's reply, because the node does not use IP
  addresses from it.
