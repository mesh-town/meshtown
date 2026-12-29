# State snapshot field notes

This document is part of the HTTP API contract. It continues section 1.3 `GET /api/state` in `WEB-API.md`, which holds the
example snapshot. The same rules apply: the node, the demo node and the frontend must use exactly the same field names, error
codes and enum values.

The lists below give exact enum values and field notes, by group.

**Node (`node.*`)**

- `node.status`: `"starting"`, `"online"`, `"offline"`, `"stopping"`. `"offline"` also applies to a node
  that started without a town key and waits for a town (`network: null`, below).
- `node.start_error` is a string with the reason if the last start (a join or a restart) failed. After the failure the
  process waits for a town again (`status` is `"offline"`). Otherwise it is `null`. A new start clears it.
- `node.version` — the binary version string. The page shows it in the "About" section of the diagnostics.
- `node.id_full` — the full node identifier. The page shows it only as a tooltip (`title`) on this node's row in
  "Towns". It is not in the page text.
- `node.identity`: `"persistent"` — the node saved its identity, so it stays the same member of this town after a
  restart. `"temporary"` — the node did not save it, so after a restart other members see this computer as a new member.
  If `node.identity` is `"temporary"`, `node.identity_reason` has a value. Otherwise it is `null`. The values are:
  - `"declined"` — the node does not save the identity because of an explicit instruction (the user started the node
    with `--no-config`).
  - `"file_preserved"` — the file on disk is **intact, and the node deliberately did not touch it**. Overwriting would
    have lost the user's data, and the node could not make a `config.json.bad-<label>` copy. So the node left the
    original unchanged. The file may contain the town key.
  - `"file_problem"` — any other problem with the file: the node has nowhere to write, the file is unreadable or
    corrupt, or the node has no place for the file. For the user this is all the same ("identity not saved because of
    the file").

  `file_preserved` is separate from `file_problem` because the user must do different things. For `file_problem` the
  usual advice is "delete or fix the file". Here that advice is destructive. The file is intact and
  may hold the only copy of the town key. So the page shows a separate text: the file is not broken, do not delete it.

  The page does not take the wording of the reason from this value. The page takes it from the `file` block (`message`
  and `field_errors`, section 1.6, `WEB-API-config.md`). The block describes the reason in plain language.
  `identity_reason` shows one thing: did the user decide this, or did a failure happen that the user has not noticed? The
  page shows the first case calmly. The second case needs attention.

  `node.identity_reason` comes from `FileReport` in the config layer (`identity_declined` and `overwrite_refused` next
  to `persistent_identity`, `CONFIG-FILE.md`). The page gets all three values as **structured fields**.

  The page does not parse the `message` text. The text is for a person and can change at any time, so the page's
  behavior must not depend on it.
- `node.invite_join` — `null` or `{"state": "waiting"|"refused", "message", "label", "expires_unix"}`:
  the progress of a join with a single-use invite (`POST /api/network/join` with a `mesh-invite2-…` string).
  `waiting` — the node looks for the members that the string names. `refused` — a final refusal; `message` has its text.
  The node removes the field in four cases: it has joined the town, a new join starts, the user creates a town, or the
  node stops. For more, see `WEB-API-config.md`, section "The `node.invite_join` field and single-use invites".
- `tunnel` is present only in builds with the tunnel helper, and only after the node has a settings file (the helper's
  files are beside it). Otherwise the key is absent. The value is
  `{"enabled", "status": "off"|"starting"|"on"|"error"|"needs_repair", "iface", "error", "hold_error"}`.
  `enabled` is the wanted state. `iface` is the physical interface that the node's own traffic uses to leave while the status is `on`. `error` is the
  reason after a failure, and `null` otherwise. `needs_repair` — a helper stopped and left the DNS changed.
  `hold_error` is the reason when the service refused the apps list or `socks.strict` while the virtual network is off, and `null`
  otherwise.
  `POST /api/tunnel/repair` (no body) asks the system for administrator rights and restores the DNS. If it succeeds,
  the answer is 200 `{"repaired": true}`. If the user refused the prompt, the repair did not finish in time, or there
  is nothing to repair, the answer is 409 `repair_failed` with the reason. In builds without the helper, the answer is
  404. The switch itself is the setting `tunnel.enabled` (`WEB-API-config.md`).
- `boot_id` — random 8 hexadecimal characters, new on every process start. A changed `boot_id` means that the node
  restarted. Then the page clears the log and reads the config again.
- `snapshot_age_ms` — the collected state's age behind this answer, in milliseconds. It is `0` before the first
  collection. The node collects the state only while the page reads it. So after an idle pause, the first answer waits
  up to 2 s for a fresh collection. If there is no fresh collection after 2 s, the answer has the old state and its age.
- `now` — seconds since node start with one decimal place, the same scale as the log lines
  (`core/node/output.rs`).

**Town (`network.*`, `members.*`)**

- `members` also has `count`, `gossip_neighbors`, `me_excluded` and `me_pending` (booleans), `admitting` (the number
  of requests to join that wait) and `admission_refused`.
- `members.closed`: `true` when an admin has closed the town to new members (the node reads this from the access
  ledger). `false` while the node is not in a town.
- `network` — `null` when the node has no readable key. On the very first run there is no town yet: the user has
  not created or joined one. Then the "Home" page shows the panel "You haven't joined a town yet" with
  the buttons "Join with an invite" and "Create town". The node does not create a town itself.
  Otherwise, `network` has `label`, `masked` and `id_hex`. It also shows who runs the town and what this node can do
  in it:
  - `root`: the town creator's full id (an admin who cannot lose the role).
  - `me_role`: `"admin"` or `"member"`.
  - `admins`: full admin ids in ascending order.
  - `can_invite`, `can_remove`, `can_set_admins`, `can_delete_network`, `can_leave`: the actions open to this node.
    The first four are `true` for an admin only. A node with no member list yet gets the flags from the key alone:
    all `false` except `can_leave`. The page shows no control whose flag is off.
  - `excluded_by`: `{"id": "<id_full>", "name": "…"}` when an admin excluded this node (`name` is the known
    member name, otherwise the short id). It is `null` otherwise, and after the node left on its own.
  - `excluded_reason`: that removal's note (a string). It is `null` if nobody gave a note, if an admin did not
    exclude the node, or if the node left on its own.

**Peers (`peers[]`)**

- `peers[].country` — the country that the member announced, or `null`.
- `peers[].checked` — the number of listed sites for which this member has a check record. `peers[].stale` is `true`
  when the newest of these records is too old.
- `peers[].name` — the node name (`config.node.name`, section 2, `WEB-API-config.md`), its own or one that the
  user changed. It can have any Unicode text.
  - The field is **optional**: the name can be absent or empty, and then the page shows `id`. This node's name is
    always there.
  - The node gets other members' names through the shared town document and matches them with peers after a delay. So
    for the first minutes after a join, some members have no names. The page must handle this.
  - The page shows the name in "Towns" instead of the `id` alone. The tooltip (`title`) with the full `id_full` is only
    on this node's row.
- `peers[].id_full` — the full identifier of **each** node, and not only of this node (unlike `node.id_full`). The page
  and the tray need it as a `route.exits` value when the user chooses exits (the checkbox puts `p.id_full` into the
  list), and not only for the tooltip. Other rows do not show it in the page text.
- `peers[].role` — `"admin"` or `"member"`. The field is present once the node has the admin list of the town, and
  absent before the node is up.
- `peers[].path`: `"direct"`, `"relay"`, `null` (no path, or it is this node).
- `peers[].exit`: on this node's row, `true`/`false` — whether exit is on for this node. On other rows,
  `true`/`false` — the value that the node announced itself (the `node/exit/` key in the shared town document).
  `null` — the node is not in the town, or there is no flag (a build without it, or the announcement has not arrived).
  The page shows "—" for `null`.
- `peers[].through_peer_bps` — integer, bytes/s: our traffic through this peer as an exit (outgoing
  EXIT connections to it; sent + received over a sliding 10 s, divided by 10). The node does not count direct exit,
  port forwarding (`PORT`), volume probes and sync. The field is always present. The value is `0` on this
  node's row and when there is no data. An old node does not send the field, so the reader treats its absence as `0`.
- `peers[].through_us_bps` — the same for this peer's traffic through our exit (incoming EXIT connections from it).
  The window, composition and defaults are the same as for `through_peer_bps`.
- `peers[].through_peer_bytes`, `peers[].through_us_bytes` — integers: the same two directions as bytes over the last 7
  UTC days. The node keeps the values across restarts, and the speed window does not cut them. The fields are always
  present. The value is `0` on this node's row and when there is no data.
- `peers[].overloaded` — `null`, or the reason that the member's exit reports for its overload: `"limit"` (the cap
  on all streams), `"share"` (one member reached its share), `"memory"` (the process memory guard), `"other"` (a word
  from a newer version). The node counts the record (`node/exit-load/` in the shared town document) only if two things
  are true: its author is online with the exit flag on, and the record's time is within 25 minutes of this node's
  clock, earlier or later. The node judges the age when it builds the snapshot, not when it reads the document. The
  row of this node comes from the live state of this process, not from the document, and only while this
  town's exit is on. An old node does not send the field, so the reader treats its absence as `null`.
- `peers[].version` — the Mesh Town program version of the member, a string like `0.1.0` (digits, letters,
  `.`, `-`, `+`, up to 32 characters). The row of this node has this build's version, like `node.version`. At
  startup, each other node announces its version with the `node/version/` key in the shared town document, if the
  recorded version is different. `null` — the member has not announced a version (a build before this field, or the
  record has not arrived), or announced an invalid one. An offline member shows the last announced version. The page
  compares the versions.

**Exit and route**

- `exit.interface` — `null` when exit traffic uses the regular routing table. Otherwise it is
  `{"name": "wg0", "state": …}`, where `state` is `up`, `down`, `missing` (no such interface on this computer) or
  `unsupported` (this system cannot bind to an interface). If `state` is not `up`, the node refuses exit connections
  (reply code 8).
- `exit.load` — `null` while this town's exit is off. Otherwise it is the load of the exit itself:
  `streams` (open now), `limit` (the cap in force), `limit_auto` (the cap that the computer memory gives; this is the
  value for the setting 0), `overloaded` (the reason as in `peers[].overloaded`, while the overload lasts, otherwise
  `null`), `admitted` and `refused` (streams over the last 10 minutes, the whole process), `members`
  (`[{id_full, admitted, refused}]`: members of this town with refusals over 10 minutes, most refused first, at most 20)
  and `elsewhere_refused` (`refused` minus the refusals listed for the members of this town; 0 with one town).
- `exit.clients` — full ids (`id_full`) of members who currently reach the internet through this node: an exit stream
  is open, or it closed less than 30 s ago. The list has members of this town only, in ascending order. `[]` — there
  are no clients, or exit is off.
  - A client that disconnected without closing the connection (a powered-off node, a link break) disappears after
    32–35 s. When the connection is lost, the node marks the client as offline among the town members. The list
    shows only online members, so the 30-second QUIC wait does not make the window longer.
  - A client that a signal stopped disappears within a second.
  - A client that left and came back within 30 s is in the list again until the end of the window, even
    with no more traffic.
- `route.state`: `"direct"` (`route.exits` is empty and `route.country` is `null` — the node connects directly);
  `"exit"` (there is at least one suitable candidate — connections go through the first one); `"unavailable"`
  (an exit or a country is chosen and there is no suitable candidate — the node refuses all new connections). The
  node and the proxy use the same functions (`proxy/route.rs`, `proxy/route_country.rs`).
- `route.country` — the value of `route.country` in the settings, a string or `null`.
- `route.exits[]` — the whole `route.exits` list in config order (not only the chosen candidate), with the current
  status of each node. If the path goes through an exit of `route.country` that the list does not name, this exit
  follows as one more element:
  - `id`/`id_full` — identifier;
  - `name` — the same value as `peers[].name` for this id (`null` if it has not arrived yet);
  - `online` — whether it is online;
  - `exit` — whether its "works as an exit" flag is on (`null` — unknown);
  - `active` — whether this node is currently the first suitable candidate (`true` for at most one element);
  - `by_country` — `true` for the element that `route.country` added, `false` for the others;
  - `overloaded` — as `peers[].overloaded` for this exit (for this node: the live state);
  - `turned_away` — `null`, or `{"refused": N, "attempts": M}`: this node's own connections to the exit over the
    last 2 minutes, while the exit keeps refusing them (at least 5 refusals and 20 % of the attempts; it ends after 2
    quiet minutes). It is never set for this node;
  - `busy` — `overloaded != null || turned_away != null`: the page and the tray use this one value;
  - `removed` — present and `true` when the member list of the town has the exclusion of this node (the node is no
    longer in the town; such an exit is also `online: false`).
- `domains[].checks[<id>].verdict`: `"ok"`, `"dns_mismatch"`, `"network_blocked"`, `"site_geoblock"`, `"antibot"`,
  `"down"` — exactly six values from `core/site_checks/reachability/verdict.rs`. `null` instead of an object — there
  is no record from this member. The connection path does not depend on these checks. The snapshot has no
  `domains[].route`.

- `domains[].checking` is `true` while this node checks the site. `domains[].checking_exits` is `true` while a check
  of the site through a member's exit runs.

**Proxy, this computer and notices**

- `socks`: `enabled`, `listen`, `strict`, `access` (`socks.access`), `ifaces` (`null` — automatic, `["*"]` — all),
  `pac_url` (`null` when the proxy is off) and `lan`.
- `socks.lan[]` — `{addr, iface}`: the proxy addresses for other devices of the local network. It is `[]` under
  `localhost`.
- `node.networks[]` — the networks of this computer: `name`, `addrs`, `default_route`, `present`, `open`, `by`
  (`auto`, `list` or `none`) and an optional `kind`. `node.networks_side` tells whose state it is: `socks`, `web`
  or `none`.
- `node.router` (boolean) says that automatic mode found a router. `node.via_iface` is the network that this
  request came through, or `null`.
- `restart_pending` — the saved settings that need a restart. `notices[]` — messages for the person
  (`kind`, `id`, `label`, `id_hex`, `by`, `by_name`, `at_unix`); `POST /api/notices/ack` closes one.

**Transport**

- `transport.self_path`: `"direct"`, `"relay"`, `null` — how this computer currently reaches the town. The values
  are the same three as for `peers[].path`, so the page parses them with one function.
- `transport.relay.serving`: `true` while the relay of this node serves a pair of other members (a session is open,
  or a pairing finished since the previous check, about every 30 seconds). It is `false` otherwise and when there is
  no relay. It is a flag, not a count. An older node omits the key: read it as `false`.
- `transport.dht.nodes`: the number of nodes in the DHT routing table. The node reads it once per directory round.
  `0` means that the table is empty. If a round cannot read it, the previous value stays.
- `transport.record.members`: the number of keys in the last roster read from the DHT, this node included. The key
  is absent until the first read.

**Ports (`ports.*`)**

- `ports.published[]` — the ports that this node shares. `proto`: `"tcp"` or `"udp"`. `local`: `"unknown"` (not
  checked), `"ok"` (the port responds), `"refused"` (does not respond). For UDP it is always `"unknown"`.
- `ports.network[]` — other nodes' ports: entries with the scope "all" and a readable value while the author is in
  the town, plus every port opened here. The ports that this node shares are not in `network`. `(node, proto, port)`
  identifies a row: TCP 53 and UDP 53 of one node are two rows. Fields:
  - `proto` — `"tcp"` or `"udp"` in every row.
  - `node` — the full identifier.
  - `online` — the same flag as in `peers[]`.
  - `published: false` — the port is open here, but there is no valid record for everyone.
  - `opened` — `state` is `"binding"` (the node is still binding a UDP socket), `"listening"` or `"bind_failed"`.
    `error` is the bind error text, and is present only with `bind_failed`.
  - `last_error` — the outcome of the last failed attempt to reach the sharing node: `null` (none yet, or the
    last attempt succeeded), `"offline"`, `"not_opened"`, `"no_service"`, `"timed_out"` or `"failed"`. For UDP the node makes the attempt when a new sender's
    first datagram arrives.
  - `web_url` — always `null` for UDP. For other ports it is the link to the port at the member's mesh address
    (`http://<name>.meshtown`, with `:port` unless the port is 80, and `https://` for 443). It is `null` if the member
    does not share the port with this node (`published: false`) or no proxy handles mesh addresses.
- `ports.own_sites[]` — the site names that this node shares: `{name, ports, state}`. `state` is `"unknown"` (not
  checked yet), `"ok"`, `"closed_address"` (the name leads only to closed addresses) or `"no_answer"`.
- `ports.network_sites[]` — the site names of other members. A row is one name of one host. The list has the names
  that the host shares with this node (`shared: true`) and every name that this node uses (`used: true`). A name that
  is used but not shared with this node any more stays in the list with `shared: false` and `ports: []`. The names
  that this node shares are not in the list. Fields:
  - `node` — the full identifier of the host, `node_name` and `online` as in `ports.network[]`.
  - `name` — the site name, in lower case ASCII.
  - `ports` — the TCP ports of the name, 1 to 16.
  - `shared` — the host shares the name with this node now.
  - `used` — the name is in `ports.used_sites` of this node, and the host is the node that the entry names.
  - `last_error` — the outcome of the last failed attempt to open the name, with the values of
    `ports.network[].opened.last_error`. It is `null` when the last attempt succeeded, and for a name that is not used.

**Log**

- `log.tail` — exactly the last 6 lines, for the "Recent events" card on "Home".
