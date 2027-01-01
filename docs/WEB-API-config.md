# HTTP API contract and config schema for the node, continued (2)

This is part 2 of 4. It continues section "1. HTTP API contract" (subsections 1.6–1.8) and section
"2. Config schema". Part 1 (1.1–1.5) is `WEB-API.md`. Part 3 (section 3) is
`WEB-API-embedding.md`. Part 4 (1.12) is `WEB-API-members.md`.

---

### 1.6 `GET /api/config` — config

For an added town (`/api/net/{slot}/config`, see 1.11 in `WEB-API.md`), the town number is the number of the
town in this node's list:

- The process fields (`exit.max_streams`, `exit.stream_window_kib`, `socks.*`, `web.*`, `log.*`, `node.memory_*`,
  `autostart.*`, `tunnel.*`) show the primary town's values, and `read_only` lists them.
- `cli_overrides` lists the town fields that launch flags set (every flag except `--key` applies to added
  towns too).
- A `PUT` does not change the process fields and gives no error. It writes only the town fields to the file of
  this town number. While this town number has no town, it answers 409 `busy`.

```json
{
  "rev": 7,
  "config": { "…": "see section 2" },
  "read_only": [
    "network.label", "network.masked", "web.enabled", "web.port",
    "autostart.available", "autostart.reason",
    "tunnel.available", "tunnel.reason"
  ],
  "restart_fields": [
    "node.recv_window_fixed_kib", "node.recv_budget_mib", "net.relay",
    "socks.enabled", "socks.port", "socks.access", "socks.ifaces",
    "checks.doh_server", "checks.provider_dns",
    "shadowsocks.enabled", "shadowsocks.port", "shadowsocks.endpoint"
  ],
  "restart_pending": [],
  "proxy_off": false,
  "cli_overrides": ["socks.port"],
  "file": {
    "path": "/Users/example/Library/Application Support/meshtown/config.json",
    "state": "ok",
    "writable": true,
    "message": null,
    "field_errors": []
  }
}
```

- `read_only` — fields that the node ignores on save. The order in `read_only`, `restart_fields`, `changed` and
  `restart_pending` follows the file's field order (rows of the `config_file::fields::FIELDS` table).
  `web.enabled` is read-only because the Mesh Town page cannot turn itself off. After that, nothing could turn
  the page on again.
- `restart_fields` — fields whose change takes effect only after a node restart. The page warns about them
  **before** the save, not after.
  - `web.port` is not listed. It needs a restart, but it is in `read_only`, so the page cannot change it. A row
    for it would do nothing. It will appear when the field becomes editable.
  - `net.relay` is listed: a save through the API writes it to the file, and the node reads it only at start.
  - `tunnel.enabled` is not listed: the node applies it at once (it starts or stops the tunnel helper). If the
    build or the system has no helper, the node rejects the change with the `not_available` code.
  - `tunnel.apps` and `tunnel.apps_mode` are not listed: the node applies them at once. A running tunnel uses the
    new list for new connections.
  - `autostart.enabled` is not listed: the save creates or removes the login entry, so the node needs no restart.
    When the person moves the switch on the page, nothing changes until the person presses Save.
- `restart_pending` — fields that the node saved but did not apply yet (the node has not restarted). For these
  fields, the page shows a bar with the text "takes effect after the node restarts".
  - For `socks.*` fields, the node compares the file with the listener that it runs. The fields stay listed after
    a restart that could not apply them (for example, the new port was busy).
  - If that restart narrowed `socks.access` from `localnet` to `localhost`, the node closes the proxy listener.
    The node does not leave the listener open to more computers than the file allows.
- `proxy_off` — `true` when the person started the node with `--no-socks` and the node runs without the proxy.
  A saved `socks.*` field then takes effect at the next start with the proxy, not at a restart. So
  `restart_pending` does not list such fields. Always `false` for an added town.
- `pinned_by_flag` — a list of `{"path", "message"}`. It names each field from `cli_overrides` whose saved value
  differs from the value at start. The message is "saved to the file; the start flag overrides it until Mesh Town
  starts without the flag". `restart_pending` does not list such a field, because a restart with the flag does not
  apply the saved value. The key is always present. The list is empty when there is nothing to report.
- `cli_overrides` — fields that the launch flags override (for example, `["socks.port"]`). The command line has
  priority over the file for each field, not for the whole document. The file's other fields stay valid.

  **The `config` document always has the file value, not the effective value.** The node does not mix flag
  values into it. The page sends the whole document when it saves (section 1.7). A flag value in the document
  would go into the file on the first save of any other setting, and nobody would notice. The page takes the
  effective value from the state snapshot (section 1.3 in `WEB-API.md`, for example `socks.listen`) and shows it
  next to the field.

  The person edits and saves a field from `cli_overrides` like any other field. The page labels it "set when the
  node was started — not changed here, will apply after a restart without the flag" and shows the value in
  effect now. Saving is **allowed**. The node must not accept an edit that changes nothing in this run without a
  warning, but the node must not forbid the edit either. The person configures the node for the future, and the
  saved value works from the next run without the flag.

  There is one exception: `network.key`, when the node starts with the key flag or an environment variable.
  `network.label` and `network.masked` then show the effective town key (the key from the flag), not the key
  from the file. This is safe because both fields are in `read_only`: the node ignores them on save, so they
  never go back into the file.
- `file` — the settings file state on disk (`CONFIG-FILE.md`, section 5.1):

  | Field | Meaning |
  |---|---|
  | `path` | where the node reads and writes |
  | `state` | one of `ok`, `created`, `unreadable`, `invalid` |
  | `writable` | whether the node can write to the directory |
  | `message` | the reason in plain language, from the node |
  | `field_errors` | fields that the node could not read from the file, as `[{"path": "socks.port", "message": "file has 80, port is in use; default 1080 used"}]` |

  Page behavior:
  - If `writable` is `false` (router image, flash drive), the page disables the "Save" button before the person
    presses it.
  - If `state` is `"unreadable"` or `"invalid"`, the page shows a bar: "an unreadable config is on disk, saving
    will replace it, a copy will go to `config.json.bad-<date>`".
  - The `field_errors` appear as a bar above the form and disappear after the first successful save.

  **The web listener computes `writable`, not the config module.** The config module only says whether the
  "read-only" bit is set on the file. It does not look at the directory. Saving also fails when the file is
  writable but the directory is not, because the node writes through a temporary file next to the target (see
  `CONFIG-FILE.md`). So `writable` is the result of a directory probe that the web listener makes on every
  `GET`/`PUT /api/config` request. The probe is cheap. A directory can change on removable media and in router
  images, and these are the places where the field matters. If the directory probe passed but the "read-only"
  bit is set on the file, `writable` is `false`: there is still no place to write.

### 1.7 `PUT /api/config` — saving the whole config

Body:

```json
{ "rev": 7, "config": { "…": "the whole document" } }
```

Success, 200:

```json
{
  "rev": 8,
  "config": { "…": "the document as the node sees it after applying" },
  "read_only": ["…"],
  "restart_fields": ["…"],
  "restart_pending": ["socks.port"],
  "proxy_off": false,
  "changed": ["socks.port", "checks.interval_sec"],
  "cli_overrides": ["socks.port"],
  "file": {
    "path": "/Users/example/Library/Application Support/meshtown/config.json",
    "state": "ok",
    "writable": true,
    "message": null,
    "field_errors": []
  }
}
```

- `changed` — the fields that the node changed (after it ignores `read_only`).
- `restart_pending` — the changed fields that wait for a restart. An empty list means that the node applied
  everything at once.
- `pinned_by_flag` — the same list as in `GET /api/config` (section 1.6). It is always present, and empty when
  nothing is pinned and changed.
- `proxy_off` — the same flag as in `GET /api/config` (section 1.6).
- The response always contains the full document. The page redraws the form from this document. The page does
  not assume that the node has already applied a value.
- `cli_overrides` and `file` have the same fields and meaning as in `GET /api/config` (section 1.6): the fields
  that launch flags currently override, and the file state after the write.
- The node allows saving a field from `cli_overrides`. The value goes into the file and works from the next run
  without the flag. This run's effective result does not change. The response returns such a field as
  **what is now in the file**, not the effective value (section 1.6: the document is always about the file).

Stale revision, 409:

```json
{
  "error": "stale_rev",
  "message": "settings were changed in another tab or by Mesh Town itself",
  "rev": 9,
  "config": { "…": "the node's current document" }
}
```

The node saves nothing. The page shows a bar with the text "The settings changed while you were editing" and a
button with the text "Reload (your changes will be lost)".

- When the person presses the button, the page redraws the form from the document that the node sent. The
  person loses the edits **explicitly**, with consent.
- The page does not merge without a warning. Without marks on the changed fields, the page cannot merge a partly
  changed document.
- The button states the consequence, not only the action. The person may have entered new values in the form
  again, and "Reload" alone does not say what the person will lose.

The node rejects invalid content with 422. The node validates **the whole document** at once and returns **all**
errors:

```json
{
  "error": "invalid",
  "message": "settings were not saved",
  "rev": 7,
  "fields": [
    { "path": "socks.port", "message": "port 80 is used by another process" },
    { "path": "checks.interval_sec", "message": "less than 30 s is not allowed" }
  ]
}
```

The node refuses with 422 a `ports.opened` list that adds a `local` port that another town of this node already
opened. The error text is `local port L is already opened in network "<name>"` (`local UDP port L …` for UDP).
The node counts ports by `(proto, local)`. If the town has no label, `<name>` is `Network` and the first four
characters of its id. Otherwise, it is the label of the town. Only a `local` that is new in the list
counts: a conflict that is already in the file does not block saving other fields.

The node refuses with 422 a `ports.used_sites` list that adds a name that another town of this node already uses. The
error text is `site "<name>" is already used in network "<name of the town>"` and the path is `ports.used_sites`. One
name goes to one town, so a connection to the name has one host. Only a name that is new in the list counts.

The errors in `fields` follow the file's field order. The error text is:

- for an editable field: the `put_text` of the table row, if the row has one (`ports.published`,
  `ports.opened`). Otherwise, the text states the expected value of the form:
  - `node.name` — "a string of at most 64 characters, non-empty after trimming whitespace"
  - `exit.interface` — "an interface name (1–64 bytes, no control characters) or null — any network"
  - `exit.internal_net` — "a list of up to 64 entries: a site such as wiki.corp.example or *.corp.example, or a private address range such as 10.20.0.0/16"
  - `web.access` — "localhost or localnet"
  - `autostart.enabled` with a wrong type — "true or false"
  - `tunnel.enabled` with a wrong type — "true or false" (in a build without the tunnel helper — "false (enabling is unavailable in this build)")
- for non-editable paths: the message that the file parser gives. For `version`, the text is "only version 1 is
  supported". For a path without a dot, the text is "an object was expected".

The revision does not increase, and no field in the settings file changes. The page marks the fields from
`fields` in color and shows `message` under each field. The texts come from the node. The page does not write
them.

Enabling something unavailable, 422 `not_available`:

```json
{
  "error": "not_available",
  "message": "only in the desktop app with the tray icon",
  "fields": [{ "path": "autostart.enabled", "message": "only in the desktop app with the tray icon" }]
}
```

The node uses the same code and shape when the system refuses to create or remove the login entry. In this
case, `message` is `could not turn on start at login: <system error>` or
`could not turn off start at login: <system error>`, and the node saves nothing.

### 1.8 Actions

All actions are `POST`. The body is JSON or empty. The response is JSON. Actions do not change the settings
file or `rev`, except `POST /api/network/join` and `POST /api/network/create`: these two actions write a new
town key into the settings file and increase `rev`.

- Town actions also exist under `/api/net/{slot}/…` and act on that town.
- If the town number already has another town, `network/join` and `network/create` answer 409 `network_present`.
- If another town number has the town, `network/join` answers 409 `net_already_added` (with `slot`); see 1.11 in
  `WEB-API.md`.
- If an admin did not make the invite, the node refuses the join after it sends the answer. Then
  `node.invite_join` becomes `{"state":"refused","message":…}`. There is no HTTP code for this refusal.
- `network/inspect`, `network/delete` and the member action `members/admin` also exist under `/api/net/{slot}/…`.

| Path | Body | Response | What it does |
|---|---|---|---|
| `POST /api/actions/find-exit` | `{"domain":"example.org"}` | 202 `{"domain":"example.org","added":true}` | The "Site won't open" scenario from "Home": adds the domain to this node's list and starts an immediate domain check on this node. This action has one path, because it is one intention of the person. |
| `POST /api/actions/check-domain` | `{"domain":"x.com"}` | 202 `{"domain":"x.com"}` | An immediate check of one domain. In the snapshot, the domain gets `checking: true`, and then an updated record. The `⟳` button in the domain row calls this action. If the domain already has `checking: true`, the answer is 409 `busy`. |
| `POST /api/actions/check-all` | empty | 202 `{"queued":7}` | The "Check all" button. |
| `POST /api/domains` | `{"domain":"figma.com"}` | 200 `{"domain":"figma.com"}` | Adds a domain to this node's list. The node does not send the domain to other members. If the name is not valid, the answer is 422 `invalid`. |
| `DELETE /api/domains?name=figma.com` | — | 200 `{"domain":"figma.com"}` | The cross button in the domain row calls this action. The name is in the parameter, not in the path, because a domain contains dots and the path would need escaping. |
| `GET /api/peer-addresses` | — | 200 `{"lines":["0652d7aa9d65bf148c912a43439090e6ac2728847144459589ae452497167056@192.168.1.14:47821", "…"]}` | It gives the same data as `transport.self_addresses`, on a separate path, so that the "Copy" button does not depend on the moment of polling. |
| `POST /api/peer-addresses` | `{"text":"9caa709ad9588475e74ad3f896feb1937bf3a5d64b101af7358f6cf2ee799d96@77.88.21.3:47821\n…"}` | 200 `{"added":2,"rejected":[{"line":"junk","message":"no @ separator"}]}` | The person exchanges peer addresses by hand when NAT is strict. The node parses the text line by line, skips empty lines, and does not treat a partial success as an error. |
| `POST /api/network/join` | `{"key":"our-gaming-room--aliens-congested-4dd5mwxvn77e6pptnnw01-glbdthzco34lodbfmhh6knwjvto4c7fqz6irhnyn367juokngaya"}` | 202 `{"label":"our-gaming-room","restart":true,"slot":"main"}`; for an invite — 202 `{"label":…,"restart":false,"waiting":true,"slot":…}` | Joins a town that another person created, with a key or an invite; see "Join, create, inspect" below. |
| `POST /api/network/create` | `{"label":"our gaming room"}` | 200 `{"key":"our-gaming-room--aliens-congested-4dd5mwxvn77e6pptnnw01-glbdthzco34lodbfmhh6knwjvto4c7fqz6irhnyn367juokngaya","label":"our-gaming-room","restart":true}` | Creates a new town; see "Join, create, inspect" below. |
| `POST /api/network/inspect` | `{"key":"<key or mesh-invite2-… string>"}` | 200 `{"label":"our-gaming-room","id_hex":"9c1e…"}`; for an invite also `place` and `slot` | Tells what a pasted key or invite is, before the person joins; see "Join, create, inspect" below. |
| `POST /api/network/delete` | `{"confirm":true}` | 200, the member list as for `members/leave` | An admin deletes the town for everyone. Without `confirm: true`, the answer is 422 `invalid`. Other answers: 409 `not_admin`, `network_deleted`. See "Members and deletion" below. |
| `POST /api/network/invite` | empty | 200 `{"invite":"mesh-invite2-…","qr":"<svg …>…</svg>","holders":1,"reach":"issuer_only"}` | The optional `?for=<note>` sets the note "for whom". `holders` and `reach` (`issuer_only`, `issuer_and_one`, `spread`) tell how many members know the invite. The "Invite a member" button calls this action. It issues a **new single-use** invite on every call; see "Invites" below. |
| `GET /api/network/key` | — | 200 `{"key":"our-gaming-room--aliens-congested-4dd5mwxvn77e6pptnnw01-glbdthzco34lodbfmhh6knwjvto4c7fqz6irhnyn367juokngaya"}`, or `{"key":null}` | The page calls it only when the person presses the "Show" button of the town key. The key stays in page memory until the town changes. To share the town, use an invite (`POST /api/network/invite`). The route returns the whole key, for embedding and debugging. |
| `POST /api/token/rotate` | empty | 200 `{"token":"…","url":"http://127.0.0.1:7777/?token=…"}` | A new persistent token (the tray and scripts read it from the `web-token` file). The old one stops working at once. A page on a computer stays signed in by its cookie and does not store the token; a page in a phone app stores the new one in `sessionStorage`. It also invalidates all cookie sessions **except this request's session**. Otherwise, a session that someone opened with a leaked token would stay valid after the revocation. It also invalidates all temporary tokens. |
| `POST /api/actions/stop` | empty | 202 `{"stopping":true}` | Stops the node. The node sends the response and then stops. The page shows the "Mesh Town is stopped" state and stops polling. |
| `POST /api/actions/restart` | empty | 202 `{"restart":true}` | Restarts the node in the same process. The node reads the settings file again, and the CLI flags stay the same. If the node is not running (offline, starting, stopping), the answer is 409 `busy`. If the node has no town key (no town yet), the restart applies the pending `socks.*` settings to the process-wide proxy and answers 202 `{"restart":true}`. The node refuses the restart with 409 `no_town` in three cases: no `socks.*` field is pending, a launch flag sets one, or the proxy cannot bind again (the text says why). |
| `GET /api/network/invite-name` | — | 200 `{"name":"<words>"}` | A random name for a new invite, for the note "for whom". A town route (`/api/net/{slot}/network/invite-name` also works). If the node cannot make a name, the answer is 500 `name_unavailable`. |
| `GET /api/apps/installed` | — | 200 `{"apps":[{"name":"…","path":"…"}]}` | The applications installed on this computer, for the app picker of virtual network mode. macOS and Linux list some. On other systems and in builds without the tunnel helper, the list is empty. A process route. |
| `GET /api/browser-probe?id=<32 hex>` | — | 200 `{"seen":true}` | Tells whether the proxy has seen the request `http://meshtown/_probe/<id>`. A page that sends this request learns if its browser uses the proxy. An `id` that is not 32 lower-case hex digits gives 400 `bad_probe`. A process route. |
| `GET /api/latest-release` | — | 200 `{"tag":"v0.3.612"}` or `{"tag":null}` | The tag of the latest release in the distribution repository on GitHub, for the tray. The answer comes from a cache at once. `null` means the tag is not known yet. After 24 hours, a request starts that asks `api.github.com` over HTTPS (after a failure, ten minutes). The node asks GitHub only for this route. A process route. |
| `POST /api/exit-internal/check` | `{"entries":["wiki.corp.example","10.20.0.0/16"]}` | 200 `{"uncovered":["wiki.corp.example"]}` | Lists the sites of the entered `exit.internal_net` list that have a private address that no listed range covers. The page shows the answer as a hint after a save. A body that is not `{"entries":[…]}` gives 400 `bad_request`. A process route. |
| `GET /api/support-report` | — | 200, a text file (`text/plain`, attachment `meshtown-report-<boot id>.txt`) | One report for a person who helps the user: version, system, state and log. The log comes from `node.old.log` and `node.log` next to the settings file, the last 16 MB of each; without `node.log` it comes from the lines in memory. The node masks the keys, invites and the page token before it sends the text. A process route. |
| `POST /api/notices/ack` | `{"id":3}` | 200 `{}` | The person closed a notice from the `notices` list of the state. No notice with this number gives 404 `not_found`; a missing or non-number `id` gives 422 `invalid`. A process route. |

### Join, create, inspect

**`POST /api/network/join`** joins the node to a town that another person created. The body is `{"key":"<key>"}`,
with an optional `keep_ports`. The route accepts three forms: the readable town key, the machine form
`mesh2-<base32>`, and a single-use invite `mesh-invite2-…` from `POST /api/network/invite`.

Without `/net/{slot}` in the path, a key goes to the primary town. For an invite, the node chooses the town number:
the one that already had this town, the primary one, or a new one. The answer has it in `slot`.

- **A key or `mesh2-`:**
  - Response 202 `{"label":"our-gaming-room","restart":true}`.
  - The node restarts and loses the connection to the current town, so the page warns the person before it
    sends the request.
  - The config changes (the new key goes into the file) and `rev` increases.
  - If the node finds an error in a word of the key, the answer is 422 `invalid_key` with the `word` field. If
    the error is in the tail of the key (the last part of the key), the answer has no `word` field.
- **An invite:** the string has no town key. It has only a single-use secret, a label and the IP addresses of
  up to five members.
  - Response at once: 202 `{"label":…,"restart":false,"waiting":true}` (`label` is `null` if there is none).
    There is no restart.
  - The node then searches for the members from the string and sends the secret over the `meshtown/invite/1`
    protocol until it gets the key or a final refusal. The `node.invite_join` field of `/api/state` shows the
    progress (below).
  - When the node gets the key, it writes the key to the settings file (using `keep_ports` from the request) and
    joins without a process restart. If the node cannot write the file, it joins anyway and writes the
    reason to the log.
  - The node uses the addresses from the string only for this join and does not write them to the config.
  - A new `join` call, town creation, or a node stop cancels the wait.
  - The answer is 422 `invalid_key` **without** `word`. The `message` field has a text for a person:
    - an old-format string `mesh-invite1-…` or a format 2 invite: "This invite has an old format. Ask for a new invite."
    - a string older than a day: "The invite has run out: it is valid for a day, and no member let this computer in during that time. Ask whoever sent it for a new one."
    - a corrupted string.
  - If the invite is used, unknown to the members, or from another town, the answer is not 422. The `refused`
    state appears in `node.invite_join`.
- `keep_ports` (optional JSON bool): if `true`, the shared ports from `ports.published` keep working in the new
  town. If the field is missing, is not a bool, or is `false`, the node stops sharing the ports. `ports.opened`
  does not change.

**`POST /api/network/create`** creates a new town. The body is `{"label":"our gaming room"}`.

- Response 200 `{"key":"our-gaming-room--aliens-congested-4dd5mwxvn77e6pptnnw01-glbdthzco34lodbfmhh6knwjvto4c7fqz6irhnyn367juokngaya","label":"our-gaming-room","restart":true}`.
- Every town has an admin. The town key contains the creator's node id
  (`label--word-word-group-<52 characters>`). The creator is the first town admin. The page advises the
  person to make a second member an admin.
- This response contains the full key. After that, only `GET /api/network/key` and the invite
  `POST /api/network/invite` return it. The page does not show the key a second time.
- The config changes (the new key goes into the file) and `rev` increases.
- `keep_ports` works as for `join`: by default, the node stops sharing the ports.
- The node ignores a `kind` field in the request.

**`POST /api/network/inspect`** tells what a pasted key or invite is, before the person joins. The body is
`{"key":"<key or mesh-invite2-… string>"}`, and the response is 200 `{"label":"our-gaming-room","id_hex":"9c1e…"}`:
the label (`null` if none) and the town identifier.

- The node does not join and does not write anything. The node only parses an invite and never uses it.
- If the key or invite is unreadable, the answer is 422 `invalid_key`, as for `join`.
- The node refuses an older-format key (`mesh1-…` or three words with a group) and an older-format invite in the
  same way. The text is "This key has an old format. Ask for a new key." or "This invite is from an older Mesh Town. Ask a town admin for a new one.".

### Invites

`POST /api/network/invite` returns `{"invite":"mesh-invite2-…","qr":"<svg …>…</svg>"}`.

- Each call issues a **new single-use** invite, valid for a day (`INVITE_TTL_SECS = 86_400`,
  `core/invite/head.rs`).
- The string has no town key. It holds:
  - a 32-byte one-time secret;
  - 4 bytes of the town identifier (the newcomer checks that the key came from that town);
  - the issue time and the label;
  - this node's IP addresses and up to 4 other members (`MAX_INVITE_PEERS = 5`).
- The node writes only the secret's hash into the town's shared document. The node records the issue
  first, and then returns the string.
- `qr` is the same string as a QR code in an SVG document (error correction level L, QR version 25 or smaller).
  If the string is too long for a QR code of that size, the value is `null`.
- Give the string to the member in person. The first person who uses the string joins the town.
- While the node is not in a town (first run, or a restart after a town change), the answer is 409 `no_town`.


### Members and deletion

In a town (`{base}` as in section 1.12, `WEB-API-members.md`):

- `POST {base}/members/admin` with `{"id":"<64 hex digits>","admin":true|false}` makes the member with this id an
  admin or a regular member. Only an admin can use this action. The creator cannot lose the role.
  - If the id is missing, or `admin` is missing or not a boolean, the answer is 400 `bad_request`. If the id is
    malformed, the answer is 422 `invalid`.
  - The reply is the member list with `changed`.
- `exclude` is one admin's decision.
- `POST {base}/network/delete` with `{"confirm":true}` closes the town for everybody. Without this body, the
  answer is 422 `invalid`. The members leave the town, and this node leaves it too. The reply is the same as for
  `members/leave`.
- Further 409 refusals:
  - `not_admin`: the action needs an admin. This includes `network/invite`:
    409 `{"error":"not_admin","message":…}`.
  - `creator`: the town creator cannot lose the role, and no one can exclude the creator.
  - `last_admin`: the only admin cannot lose the role.
  - `network_deleted`: the town was closed.

### The `node.invite_join` field and single-use invites

In `GET /api/state`, in the `node` section, the `invite_join` field is `null` (no join by invite) or an object
`{"state": "waiting"|"refused", "message": "…", "label": "…"|null, "expires_unix": 1234567890}`:

- `waiting` — the node waits for members of the town (the text is "Invite sent. Waiting for a town member to come online and accept this computer. This page will update."). `expires_unix` — the time when the invite expires (the issue
  time plus one day).
- `refused` — a final refusal. `message` is the text for a person. The reasons are: another node has already
  joined (the invite is single-use), or an admin revoked the invite; the members do not know the invite (the invite is revoked or expired, or
  the string is damaged); the time is over; or a member answered with another town's key. The page shows
  `message` without a change.

The field becomes `null` when the node gets the key and joins the town. The same happens when a new
`join` starts, a town is created, or the node stops. A refusal stays visible until a new join replaces it.

**A known limit.** The node marks an invite as used with a mark in the town's shared document. The document
reaches the members in tens of milliseconds.

- If two members receive the same string within this time (tens of milliseconds), both may give the key, and two
  nodes join with one string.
- The harm is small: the town key is the same, and two people who join with one string add only one extra
  member. Reading the marks again does not prevent this.
- If two people use the string with the same member at the same time, the member gives the key to only one of
  them.
- If the node writes the "used" mark but the key does not arrive (response timeout 5 s, or the connection
  breaks), the node marks the invite as used without a join. The newcomer sees `Internal`, and then `Used` (the
  text "another node has already joined").

---

## 2. Config schema

This section describes the whole `config` document. Values use seconds and bytes, and the document has no strings for people.

```json
{
  "version": 1,
  "node":      { "name": "finch-unwary" },
  "network":   { "label": "our-gaming-room",
                 "masked": "our-gaming-room--••••••••••••••••••••••••••••••••••" },
  "exit":      { "enabled": true, "max_streams": 0, "interface": "wg0" },
  "socks":     { "enabled": true, "port": 1080, "strict": false },
  "checks":    { "enabled": true, "interval_sec": 900,
                 "doh_server": "1.1.1.1:443", "provider_dns": null },
  "probe":     { "interval_sec": 300, "full_cycle": false },
  "route":     { "exits": [], "country": null },
  "ports":     { "published": [], "opened": [] },
  "web":       { "enabled": true, "port": 7777, "access": "localnet" },
  "log":       { "ring_lines": 2000 },
  "autostart": { "enabled": false, "available": true, "reason": "" },
  "tunnel":    { "enabled": false, "available": true, "reason": "" }
}
```

| Path | Type | Default | Constraints | Restart | Source | Where on the page |
|---|---|---|---|---|---|---|
| `version` | integer | 1 | exactly 1; anything else — 422 `invalid` | — | — | nowhere |
| `node.name` | string | generated by the node on first start: two words from the `core/members/words.rs` pool (example: `finch-unwary`) | non-empty after trimming whitespace, at most 64 characters; letters of any script are explicitly allowed, and there are no other constraints. If the page sends an empty string, the node substitutes a random name (not 422). A violation gives 422 `invalid` with `fields`, like the other fields of section 1.7 | no | — | first screen → "This computer's name" (`#home-name`) |
| `network.label` | string | — | read-only | — | — | "Diagnostics" → "Town key"; "Home" → the "Your towns" card |
| `network.masked` | string | — | read-only; the label, `--` and one `•` per character of the tail (34 for the `finch-unwary` example) | — | — (the key is not shown) | "Diagnostics" → "Town key" |
| `node.recv_window_fixed_kib` | integer | 0 | 0…65536 (`CONFIG-FILE.md`) | **yes** | `core/config/config_file/` | not shown |
| `node.recv_budget_mib` | integer | 0 | 0…65536, MiB (`CONFIG-FILE.md`) | **yes** | `core/config/config_file/` | not shown |
| `net.transports`, `net.discovery`, `net.sync` | lists and a string | see `CONFIG-FILE.md` section 8.3 | only in the file | — | `core/config/config_file/` | not shown |
| `net.relay` | string | `"network"` | section 8.3 of `CONFIG-FILE.md` | **yes** | `core/config/config_file/` | not shown |
| `shadowsocks.enabled`, `shadowsocks.port`, `shadowsocks.endpoint` | boolean; integer; string `host:port` | `false`; 8388; `""` | port 1024…65535 | **yes** | `core/config/config_file/` | "Settings" → "Phones" |
| `exit.enabled` | boolean | `true` | — | no | `core/node/config.rs`, `core/cli/commands/run/start.rs` | "Home" → "This computer" → "Allow other members to open sites through this computer"; "Members" → a switch on its own row; "Home" → the "Choose an exit" card |
| `exit.max_streams` | integer | 0 | 0…100000; `0` = by computer memory (20 on ≤128 MiB, 2000 on ≤512 MiB (150 there when `node.memory_warn_mib` is `0`), 200 otherwise); process-wide, shared by all towns; split between members only when four fifths of this ceiling or of the memory threshold (`node.memory_warn_mib`) are taken | no (on the fly; open streams are not cut) | `core/exit/limits/`, `core/node/node_ctl/live_paths.rs` | "Towns" tab → This computer → Connection limit |
| `exit.stream_window_kib` | integer | 0 | 0…65536; `0` = by computer memory (128 on ≤128 MiB, off otherwise); non-zero values below 64 count as 64; process-wide, shared by all towns | no (on the fly; new streams only) | `core/exit/limits/`, `core/node/node_ctl/live_paths.rs` | no input field |
| `exit.interface` | string or null | `null` (any interface) | 1–64 bytes, no control characters; `null` = the regular routing table | no (on the fly; open connections keep their path) | `core/iface_bind/`, `core/node/node_ctl/live_paths.rs` | "Towns" tab → This computer → Send exit traffic through |
| `exit.internal_net` | list of strings | `[]` (off) | up to 64 entries of up to 253 characters: a site (`wiki.corp.example`, `*.corp.example`) or an IPv4 address range inside 10/8, 172.16/12 or 192.168/16 (`10.20.0.0/16`, `10.20.1.5`); stored in a normal form without repeats | no (on the fly; open connections keep going) | `core/exit/internal_net/`, `core/node/node_ctl/live_paths.rs` | "Settings" → "This town" → "Internal network for exit users" |
| `socks.enabled` | boolean | `true` | — | **yes** (the port is taken at startup, `ARCHITECTURE.md`, "How the node works", item 1) | `core/node/config.rs`, `core/cli/commands/run/start.rs` (the `--no-socks` flag) | "Settings", the "Browser proxy" row — next to the port; "Home" → the "Browser proxy" card |
| `socks.access` | string `"localhost"` or `"localnet"` | `"localhost"` | an unknown value — 422 "localhost or localnet" | **yes** (in `restart_fields`) | `core/proxy/front/listen.rs` | not shown |
| `socks.ifaces` | list of strings | `[]` (automatic) | names without repeats; `[]` or `null` = automatic, `["*"]` = no limit; up to 64 names of up to 64 bytes | **yes** (in `restart_fields`) | `core/proxy/front/listen.rs` | not shown |
| `socks.strict` | boolean | `false` | when `true`, the node also refuses a request that needs an exit that is offline | no (applies at once) | `core/proxy/pac.rs` | "Settings" → "Never open sites directly" |
| `socks.port` | integer | 1080 | 1024…65535; a busy port — 422 | **yes** | `core/node/config.rs`, `core/cli/commands/run/start.rs` | "Settings" → "Proxy port (SOCKS5 and HTTP)"; the port belongs to the process (one proxy listener for all towns), not to a town number |
| `proxy.net` | string: `main` or a town id | `"main"` | 6 characters a-z, 2-7 or `main`, otherwise 422. In the primary config, a town id that is not on the node gives 404 `unknown_net`, and the node does not change the file | no (the proxy changes to the named town's exit at once) | `core/proxy/front/`, `core/web_gui/routes/config.rs` | not shown |
| `checks.enabled` | boolean | `true` | — | no | `core/node/config.rs`, `core/cli/commands/run/start.rs` (the `--set checks.enabled=false` option) | "Settings", the "Check sites from the list" row — next to the interval |
| `checks.interval_sec` | integer | 900 | 30…86400; list on the page: 300, 900, 1800, 3600, 21600 | no | `core/cli/commands/run/start.rs` | "Settings" → "How often to check sites" |
| `checks.geo_markers` | list of strings | `[]` | up to 32 phrases of up to 64 characters; only in the file (`CONFIG-FILE.md`) | — | `core/site_checks/` | not shown |
| `checks.doh_server` | string `address:port` | `"1.1.1.1:443"` | parsed as `SocketAddr` | **yes** | `core/cli/commands/run/start.rs`, `core/node/config.rs` | not shown |
| `checks.provider_dns` | string `address:port` or `null` | `null` | the same or `null` | **yes** | `core/cli/commands/run/start.rs`, `core/node/config.rs` | not shown |
| `probe.interval_sec` | integer | 300 | 5…86400; list on the page: 60, 300, 600, 1800, 3600 | no | `core/cli/commands/run/start.rs`, `core/node/config.rs` | "Settings" → "How often to check connection speed" |
| `probe.full_cycle` | boolean | `false` | only in the file | — | `core/node/config.rs` | not shown |
| `route.exits` | list of strings (full node ids) | `[]` | no repeats, up to 64 entries; the order is the priority. An id that the node cannot parse, a repeat, or too many entries give 422 `invalid` | no (on the fly — `RouteCtx::set_chosen_exits`, without reconnects) | `core/proxy/route.rs`, `core/node/config.rs` | "Nodes" — a checkbox and the order of the chosen exits in the member list |
| `route.country` | string or null | `null` | two Latin letters; `null` or a code; `XX` and other values give 422 `invalid` | no (on the fly, together with `route.exits`) | `core/proxy/route_country.rs` | not shown |
| `ports.published` | list of objects `{port, proto, name, for}`: `port` 1…65535, `proto` `"tcp"` (default; the node writes it to the file only for UDP) or `"udp"`, `name` a string up to 64 characters (none — empty), `for` — `"all"` or a list of full node ids (up to 64) | `[]` | `for` is required (if it is missing or has another value, the node refuses; it does not read it as "all"). No repeated `(proto, port)`, up to 64 entries. Any damage makes the whole list invalid: 422 `invalid` on PUT (text: `a list of publications {port, proto, name, for} without repeated (proto, port), up to 64, proto is "tcp" (default) or "udp", for is "all" or a list of ids`), `[]` and a line in `field_errors` when the node reads the file | no (on the fly — the node's table of shared ports, without reconnects) | `core/ports_sharing/`, `core/node/config.rs` | "Ports" — the ports that this node shares |
| `ports.devices` | list of objects `{port, proto, name, address, for}`: as `ports.published`, plus `address` — a private IPv4 with a port that is not 0 (10/8, 172.16/12, 192.168/16, 100.64/10 without 100.100.100.0/24); the node does not accept its own addresses | `[]` | No repeated `(proto, port)`, up to 64 entries, and no new `(proto, port)` that is also in `ports.published` (422 `ports.devices`; an overlap that is already in the file does not block other fields). Any damage makes the whole list invalid: 422 `invalid` on PUT, `[]` and a line in `field_errors` when the node reads the file | no (on the fly — the node's table of shared ports) | `core/ports_sharing/` | "Ports" — the devices that this node shares |
| `ports.sites` | list of objects `{name, ports, for}`: `name` — a host name in lower case ASCII (upper case letters and one dot at the end are cleaned; an IP address, `localhost`, `meshtown` and the names below them are refused); `ports` — 1 to 16 different TCP ports; `for` as in `ports.published` | `[]` | No repeated name, up to 64 entries. Any damage makes the whole list invalid: 422 `invalid` on PUT, `[]` and a line in `field_errors` when the node reads the file | no (on the fly — the node's table of own sites; the snapshot shows it as `ports.own_sites`: `{name, ports, state}`, `state` is `unknown`, `ok`, `closed_address` or `no_answer`) | `core/ports_sharing/sites/` | "Ports" → "Sites I share" |
| `ports.used_sites` | list of objects `{node, name}`: `name` — a site name as in `ports.sites`; `node` — the full id of the host that this node asks for the name | `[]` | No repeated name, up to 64 entries. A new name that another town of this node already uses gives 422 `ports.used_sites` with the text `site "<name>" is already used in network "<name of the town>"` (a name that is already in the file does not block other fields). Any damage makes the whole list invalid, as above (text: `a list of {name, node} without repeated names, up to 64, name is a host name in lower case ASCII, node is the id of the host`) | no (on the fly — the list of used names of the town, also while the town is stopped; open connections stay open) | `core/proxy/sites/`, `core/node/node_ctl/used_sites_link.rs` | "Ports" → "Sites shared with you" |
| `ports.opened` | list of objects `{node, port, proto, local}`: `proto` as above; the full node id, its port, the listener's local port (1…65535) | `[]` | no repeats of `(node, proto, port)` and `(proto, local)`, up to 64 entries; a new `local` that another town of this node already opened gives 422 `local port L is already opened in network "<name>"` (`local UDP port L …` for UDP) (a conflict that is already in the file does not block other fields). Any damage makes the whole list invalid, as above (text: `a list of {node, port, proto, local} without repeats of (node, proto, port) and (proto, local), up to 64, proto is "tcp" (default) or "udp"`) | no (on the fly — the opened-port listeners) | `core/ports_sharing/`, `core/node/config.rs` | "Ports" — other members' ports that this node opened |
| `web.enabled` | boolean | `true` | read-only (in `read_only`): the page cannot turn itself off, because nothing could turn it on again | — | web listener | not shown |
| `web.access` | string `"localhost"` or `"localnet"` | `"localnet"` | an unknown value — 422 `invalid`; **not** in `restart_fields`. A narrower mode (`localnet` → `localhost`) takes effect at once: the node stops admitting clients from the local network. A wider mode, when the listener socket is on `127.0.0.1`, takes effect after the process restarts. `GET /api/auth/status` shows the difference (`access` ≠ `listening`, `WEB-API.md` 1.10). The "Restart" button (a town restart) does not open the page listener again | — | `core/web_gui/auth/access.rs` | "Settings" → "Who can access the settings page" (explanation: this is only about access to the node settings, not to the town or traffic) |
| `web.ifaces` | list of strings | `[]` (automatic) | same values as `socks.ifaces`; a list that would shut out the current connection gives 422 with a `web.ifaces` field error | no | `core/web_gui/config_api/put.rs` | not shown |
| `web.port` | integer | 7777 | 1024…65535; read-only (in `read_only`, which is why it is not in `restart_fields`) | — | — | page header, no input field |
| `log.ring_lines` | integer | 2000 | 200…20000 | no | — (2,000 lines) | caption under the log window, no input field |
| `log.readers` | `null`, `"all"` or an array of full node ids | `null` | `null` (nobody), `"all"` or a list of up to 64 node ids; another value — 422 (a bad value in the file closes the log and shows in `field_errors`) | no (open readers are cut at once) | `core/member_log/`, `core/config/config_file/net_settings.rs` | "About" → "Debug" → "Let members read this log" |
| `node.memory_exit_mib` | integer | 900 | 0…1048576, MiB; `0` = off; when both this value and `node.memory_warn_mib` are non-zero, a value below the warning value is not accepted | file only | `core/node/host/process.rs` | not shown |
| `node.memory_warn_mib` | integer | 400 | 0…1048576, MiB; `0` = off; `400` means "by computer memory" (24 on ≤128 MiB, 64 on ≤512 MiB, 400 otherwise), so an explicit 400 on a computer with ≤512 MiB also counts as automatic. On such computers, the exit also refuses new streams near this value. Above 512 MiB with the default 400, it refuses only by the stream limit. Where this value refuses streams, members share the places only when four fifths of it or of `exit.max_streams` are taken | file only | `core/node/host/process.rs` | not shown |
| `autostart.enabled` | boolean | `false` | `true` enables start at login (the node creates a login entry for the current user). `false` removes the entry. The node reads the shown value from the system. `true` with `available: false` gives 422 `not_available`. If the system refuses, the answer is 422 `not_available` with the text in `fields[].message` | no (the save applies it) | — | "Settings", the switch |
| `autostart.available` | boolean | `false` | read-only | — | — | `false` without the tray build or when the node cannot read the login entry; the value sets whether the switch is gray |
| `autostart.reason` | string | "" when available, otherwise "Available only in the desktop app with the tray icon" or "could not read the login entry: <error>" | read-only | — | — | caption under the switch |
| `tunnel.enabled` | boolean | `false` | `true` or `false`; `true` with `available: false` gives 422 `not_available` | no (the node applies it at once; the `tunnel` block of `GET /api/state` shows the progress). A PUT that names `true` starts the tunnel again, also when the value did not change; use it after a failed start | — | "Settings", the switch |
| `tunnel.apps` | array of strings | `[]` | executable names (`chrome.exe`) or full paths. The node uses the list when `tunnel.apps_mode` is `selected` (an empty list then lets no app through the tunnel). In mode `all`, the node does not change the list | no (live; a running tunnel uses it for new connections) | — | — |
| `tunnel.apps_mode` | string | `"all"` | `all` or `selected`; anything else gives 422 "all or selected" | no (live; a running tunnel uses it for new connections) | — | — |
| `tunnel.available` | boolean | `true` when the build has the tunnel helper, the program is not in a Flatpak sandbox, and (on Linux) systemd runs; otherwise `false` | read-only | — | — | the switch is gray |
| `tunnel.reason` | string | "" when available, otherwise "The virtual network is not available in this build or on this system", or "The virtual network is available on Windows, macOS and Linux only" on a system without virtual network support | read-only | — | the same | caption |

The file stores `tunnel.enabled`, `tunnel.apps` and `tunnel.apps_mode`. The file does not store
`tunnel.available`, `tunnel.reason`, `autostart.available` and `autostart.reason`: the node fills them on every
start.

The file stores `autostart.enabled` only as a copy of the last choice that the person made on the page. The file
does not control the login entry: the node never creates or removes the entry from the file value, but only on a
save from the page. The system holds the real state, so the node always shows the value from the system. The
login entry is in these places:

- macOS: `~/Library/LaunchAgents/<label>.plist` (the label is the app bundle identifier, or `local.meshtown` outside
  the `.app`);
- Linux: `$XDG_CONFIG_HOME/autostart/meshtown.desktop` (`~/.config/autostart/meshtown.desktop` by default);
- Windows: the value `Mesh Town` under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`.

The config does not contain the page token, the town key, the node's domain list, and `blocked_domains` (`core/node/config.rs`: a debug flag that has no place on the page).

---

