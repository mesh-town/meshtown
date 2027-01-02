# HTTP API contract and config schema for the node

This document is the canonical contract for the HTTP API of the Mesh Town page and for the config schema. Change the
contract only in this document.

A town is a private group of computers. Only its members can reach each other. In the API, the CLI and the settings
file, a town is called `network`.

The demo node (`core/examples/web_demo/`) and the frontend (`core/web_gui/ui/vue/src/`) must match this document
exactly: field names, error codes and enum values. The `make web-check` suite (Playwright, `core/web_gui/e2e/`) tests
the demo node.

`CONFIG-FILE.md` describes how the node stores the `config` document (section 2, `WEB-API-config.md`) on disk: where
the file is, how the file stays intact after a process crash, and how config versions migrate. Both documents use one
schema, so they must not differ.

The document has these parts:

- This file — 1. HTTP API contract: 1.1 General rules; 1.2 Static files; 1.3 `GET /api/state` (example); 1.4 `GET /api/log`;
  1.5 `GET /api/log/download`; 1.14 `POST /api/idle`; 1.10 Sign-in: `/api/auth/*`; 1.11 Towns; 1.12 Members (heading and a pointer).
- `WEB-API-config.md` — 1.6 `GET /api/config`; 1.7 `PUT /api/config`; 1.8 Actions; 1.9 Backup (not done now);
  2. Config schema.
- `WEB-API-state.md` — 1.3 field notes: exact enum values for each snapshot group.
- `WEB-API-members.md` — 1.12 Members: the member list and the member actions.
- `WEB-API-embedding.md` — 3. How it gets into the binary (3.1 Where the listener sits in the entry point;
  3.2 What the web listener takes from the config module).

## 1. HTTP API contract

### 1.1 General rules

- **Listening address.** The node listens on a literal IPv4 address that the access mode `web.access` chooses
  (section 2 in `WEB-API-config.md`). The default port is 7777.
  - `localhost` — `127.0.0.1`.
  - `localnet` (default) — `127.0.0.1` and the private addresses of the networks that `web.ifaces` lets in, never public
    addresses. Every 5 seconds, the node opens new addresses and closes the addresses that are gone.
  - The node does not listen on `localhost` by name or on `::1`: the page does not listen on IPv6.
  - The mode affects only access to the node settings page, not the town or traffic.
- **Several towns.** A node can work with several towns at once. One town's routes exist under two
  paths:
  `/api/<route>` serves the primary town, and `/api/net/{slot}/<route>` serves the town with the id `{slot}`
  (`main` for the primary one). The same handler serves both. An id that names no town gives
  404 `unknown_net`. Process routes (the log, sign-in, `actions/stop`, `token/rotate`, `/api/nets`,
  `/api/overview`, `/api/notices/ack`, `/api/apps/installed`, `/api/browser-probe`, `/api/exit-internal/check`,
  `/api/latest-release`, `/api/support-report`, `/api/tunnel/repair`, `/api/idle`, `/api/shadowsocks…`) have no prefix.
  Details in 1.11.
- **Content type.** All responses are `Content-Type: application/json; charset=utf-8`, except static files and
  the log download.
- **Headers on every response:**
  `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`,
  `Content-Security-Policy: default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self' https://api.github.com http://meshtown; img-src data:; form-action 'none'; base-uri 'none'; frame-ancestors 'none'`.
  No response has an `Access-Control-Allow-Origin` header.
- **Checks on every request, in this order:**
  1. **Client IP address** (who connected). `localhost` admits only `127.0.0.0/8`. `localnet` also admits
     `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16` and `169.254.0.0/16`. The node does not admit the shared ISP
     address range `100.64.0.0/10` or public IP addresses in any mode. The node closes a rejected
     connection immediately, without reading the request. If someone narrows the mode while a connection
     is open, the next request on that connection gets 403 `bad_peer`.
  2. **`Host`** must be exactly one value: the local IPv4 address of the socket that
     accepted the connection, followed by `:<port>` (omit the port if it is 80). Examples: `127.0.0.1:7777`
     when the page opens from this computer, `192.168.1.5:7777` when the page opens from the local network. Otherwise
     the answer is 403 `bad_host`.
     The node rejects names here, including `http://localhost:7777` (DNS rebinding protection). This is the intended
     behavior.
     One exception: if the client IP address is loopback (`127.0.0.0/8`, `::1`),
     `Host` may instead be `<label>.meshtown` or `<label>.meshtown:<port>`. The label has 1–63 characters from `a-z`,
     `0-9` and `-`, and the node ignores letter case. The port is 1–65535. This is how a page that a node shares opens
     through the local proxy. The label must be a name of this computer: the name of the node in one of its towns,
     written as a host label, or that label, `-` and at least 4 characters from the start of the node id. A new name
     works at once, and the old name stops working. From any other client, and for any other name, the answer is still
     `bad_host`. A request with an
     absolute-form target (`GET http://… HTTP/1.1`) is also `bad_host`.
  3. **`Origin`.** For all methods except `GET` and `HEAD`, the request must have it, and it must be exactly
     `http://<Host>` (the same `Host` as in item 2, including an accepted `.meshtown` name). Otherwise the answer is
     403 `bad_origin`. For `GET` and `HEAD`, the node allows a missing `Origin` (a plain navigation by URL) and checks
     a present `Origin` in the same way.
     The session is in a cookie, so `Origin` also protects against a request from a foreign page. Every
     state-changing method requires `Origin`, not only `POST`, `PUT` and `DELETE`.
     On `/api/*`, the node also reads `Sec-Fetch-Site`. A request passes without this header, with `same-origin` or
     with `none`. With any other value, the answer is 403 `bad_origin`.
  4. **Credentials.** The node checks credentials in this order: a valid session cookie (see 1.10), and then the
     persistent token.
     The token is the `X-Meshtown-Token` header or the `?token=` parameter in the URL. The node compares the token
     byte by byte in constant time. A temporary token does not work here: only `POST /api/auth/token` accepts it.
     If nothing matches, the answer is 401 `bad_token`.

     All `/api/*` paths require credentials, except `GET /api/auth/proof`, `GET /api/auth/status`,
     `POST /api/auth/token` and `POST /api/auth/login`. Static page files do not need credentials. The reasons are:
     - The browser requests `<link href="css/…">` and `<script src="bundle/app.js">` automatically, so these requests
       cannot carry a header, and `?token=` cannot be added to the static `index.html`.
     - The node cannot require credentials on `/` either. After `history.replaceState`, the address bar no longer has
       the token. A plain refresh with F5 would then give 401 instead of the page.
     - The static files are a constant that the build puts into the binary. They contain no node state, key or token,
       so reading them from a foreign page is useless.

     All data and all commands on `/api/*` need credentials. Checks 1–3 apply to everything, including static files.
- **Session cookie:** `meshtown_<first 10 characters of the node public key>=<id>; Path=/; HttpOnly;
  SameSite=Strict; Max-Age=604800` (7 days from sign-in, the node does not extend it), without `Secure` because the node
  serves the page over HTTP.
  - The node key in the name stops two nodes on one computer from overwriting each other's sessions
    (a cookie does not distinguish ports).
  - The session id is 32 random bytes in the same text form as the token.
  - The session table is in process memory, so a node restart ends all sessions.
  - A session works only from the client IP address that opened it. From another address the request gets 401
    `bad_token`; the session stays for its own address.
- **Plain HTTP limits.** The node serves the page over HTTP without TLS. On a local network, the password, token and
  cookie travel in clear text, and anyone on the local network can intercept them. The `localhost` mode does not
  expose them to the local network.
  - The node serves at most 64 connections from `127.0.0.1` at once. From all other addresses it serves at
    most 64 at once, and at most 16 from one address. The node closes a connection over a limit and sends no reply.
  - The whole request body must arrive in 30 seconds, or the node replies 408 `body_timeout`.
  - If you share the page port with the town through `ports.published`, the page receives the connection from the IP
    address `127.0.0.1` (the node itself connects to the local port), and the connection bypasses the access mode. A
    town member can then guess the password, and the guesses share the attempt counter with the owner on
    `127.0.0.1`. Do not share the page port.
  - On a router, the `localnet` mode listens on the private addresses of the networks that `web.ifaces` lets in.
    The automatic `web.ifaces` closes the WAN interface, and the client IP filter accepts private IP addresses.
    If the WAN address from the ISP is private (`10/8`, `172.16/12`), only the WAN firewall blocks strangers (OpenWrt
    drops incoming WAN connections by default).
- **Error body.** Always `{"error":"<code>","message":"<in English>"}`, plus the fields specified for
  the particular code.

The full code list:

| HTTP | `error` | When |
|---|---|---|
| 400 | `bad_json` | the body did not parse as JSON |
| 400 | `bad_request` | a required request field is missing, or the request has a `Transfer-Encoding` header |
| 400 | `bad_probe` | the probe `id` is not 32 lower-case hex digits (`WEB-API-config.md`) |
| 400 | `bad_password_format` | the password is shorter than 8 or longer than 256 characters (1.10) |
| 401 | `bad_token` | no credentials (session or persistent token) or the token is wrong; for a token exchange — the token did not match |
| 401 | `bad_password` | the sign-in password did not match (1.10) |
| 403 | `bad_peer` | the current access mode does not admit the client IP address (1.1, item 1) |
| 403 | `bad_host` | a foreign `Host` or an absolute-form target |
| 403 | `bad_origin` | a foreign or missing `Origin` on a state-changing method, or a `Sec-Fetch-Site` of another page on `/api/*` |
| 403 | `token_only` | a password reset or a sign-in link works only with the persistent token in the header (1.10) |
| 404 | `not_found` | unknown path, or the object that the request names does not exist |
| 404 | `unknown_net`, `no_key` | no town has this id; no access key has this name |
| 405 | `bad_method` | the path does not support the method |
| 408 | `body_timeout` | the request body did not arrive in 30 seconds; the reply has `Connection: close` |
| 409 | `no_password` | sign-in by password, but no password is set or the file is unreadable (1.10) |
| 409 | `no_storage` | nowhere to save the password: the node has no directory for the file (1.10) |
| 409 | `stale_rev` | the config revision is stale: another tab, the node itself or a hand edit of the file changed it (`rev` is in the file and stays after a node restart). The body has the current `rev` and `config` |
| 409 | `busy` | the previous identical action is still running: a repeated `find-exit`/`check-domain` for the same domain while it has `checking: true`, and a repeated `check-all` while the previous queue has not drained |
| 409 | `no_town` | the node has no town yet: it waits for an invite or for the person to create a town (for example, `POST /api/network/invite` and a restart with no pending proxy settings) |
| 409 | `not_admin`, `creator`, `last_admin`, `left`, `self_target`, `not_member`, `not_pending`, `no_effect`, `not_issuer` | a member action or an invite edit is refused (1.12, 1.13) |
| 409 | `network_deleted`, `network_present`, `net_already_added`, `too_many_nets` | the town is deleted; this town number already has a town; another town number has this town; the node has the most towns it can have (1.11) |
| 409 | `name_used`, `key_limit` | an access key has this name already; the node has too many access keys (1.11) |
| 409 | `repair_failed` | the DNS repair did not succeed (`WEB-API-state.md`) |
| 409 | `member_offline`, `denied_by_me`, `denied_by_member`, `log_closed`, `log_busy`, `log_empty`, `log_unsupported`, `log_failed` | the node cannot read the log of a member (`WEB-API-members.md`) |
| 413 | `too_large` | the body is larger than 256 KiB |
| 422 | `invalid` | the document failed validation; the body has `fields` (empty for a refused action) |
| 422 | `invalid_key` | the town key did not parse. If the error is in one word, the body has `word`: the word that caused the error |
| 422 | `not_available` | enabling something this build does not have (start at login without the tray) or the system refused to create or remove the login entry |
| 429 | `too_many_attempts` | too many failed sign-in attempts from this IP address; the `Retry-After` header is the seconds until the next attempt (1.10) |
| 503 | `stopping` | the node is already stopping |
| 500 | `config_write_failed` | the node could not write the settings file (no permission, disk full). The node applies nothing, and `rev` does not grow. The node must not apply a setting without saving it, because it would then behave differently from its own file |
| 500 | `name_unavailable`, `key_file` | the node cannot make an invite name; the access key file failed |
| 500 | `internal` | everything else |

### 1.2 Static files

| Method | Path | Content type |
|---|---|---|
| GET | `/` | `text/html; charset=utf-8` |
| GET | `/css/NN-*.css` (11 files, see `core/web_gui/ui/css/`) | `text/css; charset=utf-8` |
| GET | `/bundle/app.js` (built Vue, committed, `make web-build`) | `text/javascript; charset=utf-8` |

These paths do not require credentials (the reason is in 1.1). The node checks the client IP address, `Host` and
`Origin`. The node serves no directory listing. Any other path gives 404 `not_found`, including `/favicon.ico`.

The `<head>` has `<link rel="icon" href="data:,">`, so the browser does not request `/favicon.ico` and does not fill
the console with errors. The page replaces this icon with a ring icon `data:image/svg+xml,…`.
This is why the CSP allows `img-src data:`, only for the tab icon. `data:` images do not execute
code, and `default-src 'none'` stays.

### 1.3 `GET /api/state` — state snapshot

The node sends the full state on every request; there are no partial responses. The path
`/api/net/{slot}/state` answers for one town. Besides the fields below, every state has:

- `api` — the multi-town reply version (`2`);
- `slot` — the id of the town that the state describes;
- `nets` — a short summary of every town of the node (see 1.11).
- `web` — the page settings: `access`, `listening`, `ifaces` and `access_chosen`. `access_chosen` is a bool: the owner has chosen `web.access`. `PUT /api/config` with `web.access` and `meshtown access page` set it.

Example (the values are examples, and `null` is allowed where marked). The example does not show every field;
`WEB-API-state.md` lists more of them:

```json
{
  "boot_id": "b3f1c2a9",
  "snapshot_age_ms": 420,
  "now": 1861.4,
  "config_rev": 7,
  "node": {
    "status": "online",
    "version": "0.5.0",
    "invite_join": null,
    "id": "254b24c7d9",
    "id_full": "254b24c7d9e8...",
    "uptime_sec": 67320,
    "rss_kib": 14648,
    "rss_peak_kib": 16486,
    "start_error": null,
    "web_addr": "127.0.0.1:7777",
    "identity": "persistent",
    "identity_reason": null
  },
  "network": {
    "label": "our-gaming-room",
    "masked": "our-gaming-room--••••••••••••••••••••••••••••••••••",
    "id_hex": "9c1e...",
    "root": "0652…",
    "me_role": "admin",
    "admins": ["0652…"],
    "can_invite": true, "can_remove": true, "can_set_admins": true, "can_delete_network": true, "can_leave": true,
    "excluded_by": null,
    "excluded_reason": null
  },
  "members": { "count": 3, "gossip_neighbors": 2, "me_excluded": false, "admitting": 0, "me_pending": false, "admission_refused": false, "closed": false },
  "socks": { "enabled": true, "listen": "127.0.0.1:1080", "strict": false },
  "exit": { "enabled": true, "domains": 7, "clients": ["9f3a…"], "interface": null,
    "load": { "streams": 12, "limit": 256, "limit_auto": 512, "overloaded": null, "admitted": 940, "refused": 3,
              "members": [{ "id_full": "9f4a0c71e8fb...", "admitted": 800, "refused": 3 }], "elsewhere_refused": 0 } },
  "transport": {
    "self_path": "direct",
    "relay": { "serving": false },
    "dht": { "joined": true, "nodes": 8, "last_publish_sec": 137 },
    "record": { "published": true, "ttl_sec": 900, "read_sec": 14, "members": 3 },
    "self_addresses": [
      "0652d7aa9d65bf148c912a43439090e6ac2728847144459589ae452497167056@192.168.1.14:47821",
      "0652d7aa9d65bf148c912a43439090e6ac2728847144459589ae452497167056@77.88.21.3:47821",
      "0652d7aa9d65bf148c912a43439090e6ac2728847144459589ae452497167056@https://relay.example.net./"
    ]
  },
  "peers": [
    {
      "id": "254b24c7d9", "id_full": "254b24c7d9e8...", "name": "finch-unwary",
      "self": true, "online": true, "path": null, "rtt_ms": null, "exit": true,
      "version": "0.5.0", "checked": 7, "stale": false, "last_seen_sec": 0,
      "through_peer_bps": 0, "through_us_bps": 0, "overloaded": null
    },
    {
      "id": "9f4a0c71e8", "id_full": "9f4a0c71e8fb...", "name": "red-pond",
      "self": false, "online": true, "path": "relay", "rtt_ms": 186, "exit": true,
      "version": "0.5.0", "checked": 5, "stale": false, "last_seen_sec": 12,
      "through_peer_bps": 1048576, "through_us_bps": 0, "overloaded": "share"
    },
    {
      "id": "c03b55d2af", "id_full": "c03b55d2af71...", "name": "willow-candid",
      "self": false, "online": false, "path": null, "rtt_ms": null, "exit": null,
      "version": null, "checked": 7, "stale": true, "last_seen_sec": 254,
      "through_peer_bps": 0, "through_us_bps": 0, "overloaded": null
    }
  ],
  "domains": [
    {
      "name": "example.org",
      "checks": {
        "254b24c7d9": {
          "verdict": "network_blocked", "reason": "TLS connection reset",
          "dns_ms": 21, "tcp_ms": 34, "tls_ms": 0, "http_ms": 0,
          "status": 0, "bytes": 0, "stalled": false, "age_sec": 142
        },
        "1bd2ec32a5": {
          "verdict": "ok", "reason": "HTTP 200",
          "dns_ms": 18, "tcp_ms": 29, "tls_ms": 41, "http_ms": 248,
          "status": 200, "bytes": 5765, "stalled": false, "age_sec": 96
        },
        "9f4a0c71e8": { "verdict": "ok", "reason": "HTTP 200", "dns_ms": 22, "tcp_ms": 44, "tls_ms": 60, "http_ms": 310, "status": 200, "bytes": 5420, "stalled": false, "age_sec": 300 },
        "c03b55d2af": null
      },
      "checking": false
    }
  ],
  "route": {
    "state": "exit",
    "country": null,
    "exits": [
      {
        "id": "1bd2ec32a5", "id_full": "1bd2ec32a56f...", "name": null,
        "online": true, "exit": true, "active": true, "by_country": false,
        "overloaded": "limit", "turned_away": { "refused": 7, "attempts": 20 }, "busy": true
      }
    ]
  },
  "ports": {
    "published": [
      { "port": 8080, "proto": "tcp", "name": "web", "local": "ok", "device": null },
      { "port": 53, "proto": "udp", "name": "dns", "local": "unknown", "device": "192.168.1.50:53" }
    ],
    "network": [
      {
        "node": "1bd2ec32a56f...", "node_name": null, "online": true,
        "port": 80, "proto": "tcp", "name": "site", "published": true,
        "opened": { "local": 9000, "state": "listening", "error": null, "last_error": null },
        "web_url": "http://home-box.meshtown"
      },
      {
        "node": "1bd2ec32a56f...", "node_name": null, "online": true,
        "port": 53, "proto": "udp", "name": "dns", "published": true,
        "opened": { "local": 2053, "state": "listening", "error": null, "last_error": "failed" },
        "web_url": null
      }
    ]
  },
  "log": {
    "tags": ["auth","check","checks","console","dht","docs","domains","exit","get","gossip","member","net","node","path","probe","relay","route","socks","status"],
    "ring_lines": 2000,
    "first_seq": 1,
    "last_seq": 4127,
    "tail": [
      { "seq": 4122, "t": 141.3, "tag": "socks", "text": "example.com:443 via 9f4a0c71e8: success, received 18204 bytes, sent 921 bytes, 571 ms" },
      { "seq": 4123, "t": 180.0, "tag": "status", "text": "members 3, gossip peers 2, domains 7, checks 14, memory 14712 KiB" }
    ]
  }
}
```

Field notes and exact enum values for every snapshot group (node, town, other nodes, exit and route,
transport, ports, log) are in `WEB-API-state.md`.

### 1.4 `GET /api/log` — log

Parameters:

- `after` — integer, optional;
- `limit` — 1…2000, default 500;
- `net` — a town id, optional: the response has only the lines written for that town, and no process-wide lines;
  `main` means the main town.

There are no other parameters, and there is no `tag` parameter. The page filters the log by tag and searches it by
substring. The node does not, because the whole buffer is already on the page. If the node filtered the log, the page
would download the log again each time a chip (a tag button on the page) changes, and the `after` cursor would no
longer continue in order.

```json
{
  "boot_id": "b3f1c2a9",
  "first_seq": 2128,
  "last_seq": 4127,
  "gap": false,
  "lines": [
    { "seq": 4124, "t": 240.6, "tag": "member", "text": "- c03b55d2af: not responding for 4 min (members: 2)" },
    { "seq": 4125, "t": 241.0, "tag": "gossip", "text": "peer - c03b55d2af" }
  ]
}
```

- `lines` are in ascending `seq` order, with no gaps inside the response.
- `gap: true` means that the requested `after` is older than `first_seq`, because the node has already removed some
  lines from the ring buffer. The page clears the window and draws the lines that it received.
- `text` is a ready-made string **without** the timestamp and tag. The page assembles them in the format of
  `core/node/output.rs`: `"+" + t.toFixed(1).padStart(7) + "s [" + tag + "] " + text`. So the node does not
  repeat what is already in the fields.
- `net` (string) is present on a line only while more than one town runs and the line belongs to one of them.
  Otherwise the line has exactly the four fields above. With several towns, the page shows it as `[<net>] `
  before `text`.

### 1.5 `GET /api/log/download` — log download

Returns the whole buffer as `text/plain; charset=utf-8`, with lines in the exact node format
(`+  141.3s [socks] …`) and the header `Content-Disposition: attachment; filename="meshtown-<boot_id>.log"`.
While more than one town runs, lines that belong to a town have `[<id>] ` before the text
(`+  141.3s [socks] [ab2c3d] …`); other lines are unchanged.

The node accepts credentials as for every other route (1.1). The download is a plain navigation without headers, so the
browser sends the session cookie automatically, and the persistent token goes in the `?token=` parameter.

### 1.14 `POST /api/idle` — idle mode

The body is `{"idle": true}` or `{"idle": false}`. The answer is 200 with the same object. A body without the bool field
`idle` gives 400 `bad_request`. In idle mode the node sends the keepalive of all links one time every 20 s.
The Android app calls this route: the mode is on while the app is hidden and the tunnel is off. With the tunnel on, the
mode is on while the app is hidden, the screen is off and one of these is true:

- The path through the exit has answered.
- The path has not answered for 5 minutes or longer.

The mode stays until the node process ends. A new process starts with the mode off.

### 1.10 Signing in to the page: `/api/auth/*`

All endpoints pass the 1.1 checks (client IP address, `Host`, `Origin`); state-changing methods need `Origin`. Errors have
the usual form `{"error","message"}`. The `via` field says how the session was opened:

- `"token"` — the persistent token (the tray and scripts read it from the `web-token` file), or the temporary token of a
  sign-in link for the desktop window;
- `"temp"` — a temporary token from the node output or from a sign-in link for a browser;
- `"password"` — a password;
- `null` — the request has no credentials.

| Method, path | Credentials | Body | Response | Errors |
|---|---|---|---|---|
| GET `/api/auth/proof?nonce=<64 characters from 0-9 and a-f>` | not needed | — | 200 `{"proof":"<64 characters from 0-9 and a-f>"}` | 400 `bad_request`, 503 `stopping` when the page is about to release its port |
| GET `/api/auth/status` | not needed | — | 200 `{"password_set":bool,"access":"localhost"\|"localnet","listening":same,"via":null\|"token"\|"temp"\|"password"}` | — |
| POST `/api/auth/token` | not needed | `{"token":"…"}` | 200 `{"via":"temp"\|"token"}` and `Set-Cookie` | 400 `bad_request`, 401 `bad_token`, 429 `too_many_attempts` with `Retry-After` |
| POST `/api/auth/login` | not needed | `{"password":"…"}` | 200 `{"via":"password"}` and `Set-Cookie` | 400 `bad_request`, 401 `bad_password`, 409 `no_password`, 429 `too_many_attempts` |
| POST `/api/auth/logout` | any | `{}` | 200 `{}` and `Set-Cookie` with `Max-Age=0` | — |
| PUT `/api/auth/password` | session or token | `{"password":"…"}`, 8–256 characters | 200 `{"password_set":true}` | 400 `bad_request`, 400 `bad_password_format`, 409 `no_storage`, 500 `internal` |
| GET `/api/shadowsocks` | session or token | none | 200 `{"enabled","port","endpoint","socks_enabled","keys":[{"name","created_at","member"}]}`; no pre-shared key | 500 `key_file` |
| POST `/api/shadowsocks/keys` | session or token | `{"name":"…"}`, 1–32 characters | 200 `{"name","link","qr"}`; `link` (`ss://`) and `qr` (SVG) are `null` while `shadowsocks.endpoint` is empty | 400 `bad_request`, 409 `name_used`, 409 `key_limit`, 409 `no_storage`, 500 `key_file` |
| POST `/api/shadowsocks/keys/link` | session or token | `{"name":"…"}` | 200 `{"name","link","qr"}` of an existing key | 400 `bad_request`, 404 `no_key`, 409 `no_storage`, 500 `key_file` |
| POST `/api/shadowsocks/keys/member` | session or token | `{"name":"…","member":bool}` | 200 `{"name","member"}`; with `member` true the key has the rights of a member node (the names and sites of the town, the shared ports); the pages and the local network of this node stay closed; the server closes the open connections of the key within 30 seconds after a change | 400 `bad_request`, 404 `no_key`, 409 `no_storage`, 500 `key_file` |
| DELETE `/api/shadowsocks/keys` | session or token | `{"name":"…"}` | 200 `{"removed":true}`; the server closes the connections of the key within 30 seconds | 400 `bad_request`, 404 `no_key`, 409 `no_storage`, 500 `key_file` |
| POST `/api/auth/reset` | only `X-Meshtown-Token` | empty | 200 `{"urls":[…],"expires_sec":600}` | 403 `token_only`, 500 `internal` |
| POST `/api/auth/link` | only `X-Meshtown-Token` | empty, or `{"window":true}` | 200 `{"urls":[…],"expires_sec":600,"password_set":bool}` | 403 `token_only` |

A program that has the persistent token must make sure that the node knows the same token before it sends the token. The node proves this through `/api/auth/proof`:

- `proof` is HMAC-SHA256 in lower-case hex. The key is the bytes of the token text. The message is the line
  `meshtown page proof v1`, the address and the nonce, with one newline character between them and none at the end.
- The address is the local IP address and port of the connection that the node accepted, for example
  `127.0.0.1:7777`. An IPv6 address is in square brackets. The port is always present, also when it is 80.

The steps for a program are:

1. Make a new random nonce of 32 bytes for each connection.
2. Send `GET /api/auth/proof?nonce=<hex of the nonce>` over HTTP/1.1. Do not send the token in this request.
3. Compute the value with the address that you connected to, and compare it with `proof`.
4. If the values are equal, send the request with the token on the same connection. If they are not equal, or the
   status is not 200, close the connection and do not send the token.

What each endpoint does:

- **`status`** — the page uses it to decide what to show: the sign-in screen, the first-password screen or
  the shell.
  - `access` is the mode from the settings. `listening` is the IP address that the process listens on right now.
  - They differ until a node restart applies a wider mode (`localhost` → `localnet`). A narrower mode takes
    effect at once.
  - An unreadable password file counts as "no password" (`password_set:false`); sign-in is then by token only.
- **`token`** — exchanges a token for a cookie. It accepts a temporary token or the persistent one.
  - A temporary token works once (the first use spends it), stays valid for 10 minutes, stays in process
    memory, has 52 characters, and no more than 8 are valid at once.
  - The token of a sign-in link for the desktop window opens a session with `via` `"token"`. Any other temporary
    token opens a session with `via` `"temp"`.
  - The attempt limiter does not apply to a valid temporary token. The node accepts it from a blocked address and
    does not change the failure count. A token of 256 random bits cannot be guessed. Any other token goes through
    the limiter.
  - A temporary token works only on this path, not as a header or as `?token=` on other paths.
  - When the page opens with `?token=` in the URL, the page calls this endpoint and removes the token from the
    URL.
- **`login`** — checks the password. The comparison (PBKDF2-HMAC-SHA256, 600,000 iterations) runs on a background
  thread, one at a time, so it does not occupy the node's worker threads. The node reads the password file on
  every sign-in (format: `CONFIG-FILE.md`, section 8.2), so `password reset` on a running node takes effect at
  once.
- **`password`** — sets or changes the password without asking for the old one (the session has already proven
  ownership). A change invalidates all other sessions and all live temporary tokens. The node counts the length in
  characters.
- **`reset`** — the same as `meshtown password reset`. It deletes the password file and invalidates all sessions and
  all temporary tokens that it issued before. Then it issues a new temporary token (after the reset, only this token
  works). It returns sign-in URLs with that token. With `localnet`, it returns two URLs: one for `127.0.0.1` and one
  for the local network IP address, if the node finds it. Only the persistent token in the header works; a cookie and
  `?token=` do not. The attempt limiter does not count this endpoint.
- **`link`** — the same as `meshtown open`. It returns sign-in URLs without changing the password, the sessions or
  earlier temporary tokens. If no password is set, the URLs have a new temporary token. If a password is set, the URLs
  have no token (`password_set:true`). Only the persistent token in the header works.
  - With the body `{"window":true}`, the link is for the desktop window. `urls` has one address,
    `http://127.0.0.1:<port>/?token=…`, also when a password is set. The token opens a session with `via` `"token"`.
    Any other body asks for the link for a browser.
- **`logout`** — closes the request's session and erases the cookie; without a session it only erases the cookie.
- `POST /api/token/rotate` (1.8 in `WEB-API-config.md`) invalidates all sessions except the request's session, and all
  temporary tokens.

**Attempt limiter** — by client IP address, separately for each IP address:

- 5 failures in 15 minutes block the IP address for 60 seconds. Each next failure after the block ends doubles the
  period, up to 15 minutes.
- While an IP address is blocked, `token` and `login` answer 429 with `Retry-After` (seconds, at least 1). They do not
  check the password, and the attempt does not count as a failure. A valid temporary token is an exception:
  `token` accepts it.
- Success resets the counter, except the exchange of a temporary token. A failed token exchange is also a failure.
- There is no global counter. Otherwise anyone on the local network could block the owner.
- The table holds up to 1024 IP addresses.

**Sessions:**

- The node keeps no more than 64 sessions at once. When the limit is reached, the node removes the oldest session. A
  session lasts 7 days from sign-in, and the node does not extend it.
- A session works only from the client IP address that opened it. If the address of the device changes, sign in again.
  The persistent token is not tied to an address.
- The persistent token, `X-Meshtown-Token` and `?token=` work for the tray, e2e and scripts.
- There is no CSRF token. A state-changing method requires `Origin`, and the node checks it against `Host`. The cookie
  is `SameSite=Strict; HttpOnly`. So a foreign site can neither send the cookie nor forge `Origin`.

### 1.11 Towns: `/api/net/{slot}`, `/api/nets`, `/api/overview`

A town number (the town's number in this node's list) stands for one town that the node works with. Its id is six
characters `[a-z2-7]`. The primary town's id is `main`. A town number may be empty: it waits for a town key (see
`network/join` and `network/create`).

**Route classes.** The town routes exist twice: under `/api` for the primary town and under
`/api/net/{slot}` for any town. They are `state`, `config`, `peer-addresses`, `network/key`, `network/invite`,
`network/join`, `network/create`, `network/invites`, `network/invites/label`, `network/invites/revoke`,
`network/invites/text`,
`network/invite-name`, `domains`, `actions/find-exit`, `actions/check-domain`, `actions/check-all`,
`actions/restart`, `network/inspect`, `network/delete`, `members` and
`members/{exclude,unexclude,admit,block,unblock,leave,admin,log}`.

All other routes are process routes and exist once, without a prefix. `/api/net/{slot}/log` does not exist (404
`not_found`), because the log belongs to the process. To filter the log, use `?net=`. The path of a town number that
someone left, or of a town number that does not exist, gives 404 `unknown_net`.

**`NetBrief`** — one town's short form, used in `nets`:

| Field | Meaning |
|---|---|
| `id` | the town number id |
| `label`, `id_hex` | the town label and its identifier; `null` for an empty or broken town number |
| `status` | the node status of the town number, or `broken` |
| `exit_enabled`, `proxy` | the town number offers an exit (a node that opens sites for other members); `proxy` is `true` for exactly one live town number (see below) and `false` for the others and for broken town numbers |
| `route_state`, `exits` | how the node routes traffic and the exits in use; `route_state` is `direct`, `exit`, `unavailable` or `removed` (no exit can be used and every exit in `route.exits` is removed from the town) |
| `members_admitting` | the number of nodes that wait for admission |
| `joining`, `me_excluded`, `me_pending` | the node is using an invite; this node is excluded (the member list excludes it, or every reachable member refuses it as excluded); its admission is pending |
| `peers_online`, `peers_total` | the number of other nodes online and the number of all known other nodes |
| `me_admin`, `can_invite` | whether this node is an admin, whether it may invite. A broken town number: `false, false`; a town number without a key: `false, true` |
| `excluded_by`, `excluded_reason` | the name (or short id) of the admin who removed this computer and the note given with it; `null` when none, and always `null` for a computer that left on its own |
| `admission_refused` | `true` when the town does not admit this computer: it is not excluded, removed or pending, no other member is online, and at least one member refused it (`last_refusal.side == "them"`, reason not `unlisted`). The node adds no delay: the page waits before it shows the value. `state.members.admission_refused` has the same value. `false` for a broken town number |

**The `proxy` flag.** It marks the town number that `proxy.net` of the primary config names (`main` by default). The
local proxy (SOCKS, HTTP, PAC, system proxy) goes through the town of that town number.

- If `proxy.net` names a town that the node did not load, `proxy` is `false` everywhere and the proxy refuses
  connections.
- If the proxy town number is not `online`, the proxy refuses connections until it is up.
- A `PUT` that changes the non-empty `route.exits` or sets `route.country` of a town number, or `proxy.net` of the primary config, gets its
  answer after the node has switched the proxy. If the switch fails, the answer is still 200. Read the true state from
  `proxy`, not from the `PUT` answer.

A broken town number (the node could not use its files) has no node: `status` is `broken`, flags are `false`,
counters are 0, `label` and `id_hex` are `null`. Its only action is `POST /api/net/{slot}/members/leave`. Every other
path of this town number gives 404 `unknown_net`.

**`GET /api/nets`** — 200 `{"api":2,"nets":[NetBrief…]}`: the primary town first, then the other towns in
the order in which the node started them, and broken town numbers last.

**`POST /api/nets`** — adds an empty town number that waits for a town key. The body is a JSON object (`{}`). The
answer is 201 `{"slot":"<id>","fresh":true,"nets":[…]}` for a new town number. If an empty town number already waits, the answer is
200 with `"fresh":false`: the node returns that town number and adds none. A town number that uses an invite is not
empty, so the node adds a new town number. At the limit (8), the answer is 409 `too_many_nets` with `limit`. If the
node cannot add towns (it is stopping, or it runs without a settings file), the answer is 409 `busy`.

**`GET /api/overview`** — the answer is 200 `{"api":2,"nets":[…],"slots":[…],"restart_slots":[…],"notices":[…]}`. Each element of
`slots` is `{"slot":"<id>","state":{…},"members":{…}}`. `state` and `members` hold what `/api/net/{slot}/state` and
`/api/net/{slot}/members` would answer. `members` is `null` where that route answers an error (no town), and
both are `null` for a broken town number. `restart_slots` lists the town numbers with settings that wait for a
restart. `notices` is the same list as in the state (`WEB-API-state.md`).

**Leave town: `POST /api/net/{slot}/members/leave`** (also `/api/members/leave` for the primary
town). The body is `{"confirm":true}`. Without it, the answer is 400 `bad_request`. The node first records its own
leaving in the town (if it has one), and then removes the town number:

- An added town number disappears at once (its path then gives 404 `unknown_net`). The node stops it in the
  background and moves its folder to `nets/left-<id>-<time>/`. If a neighbor (a node that this node keeps a direct
  gossip link to) was online, the node waits a few seconds before it stops the town number, so that the record reaches
  the neighbor.
- The primary town stays as an empty town number with a new node identity. The node removes its key and its shared ports
  from the settings file and moves its files to `nets/left-main-<time>/`. The page needs no
  restart. After a process restart, the page cookie's name changes, so the person must sign in again.
- The answer is 200 `{"left":bool,"announced":bool,"nets":[…]}` plus the member list fields of the other `members/*`
  replies (`me`, `members`, `counts`, …; with no members and zero counts when the town number had no town or is
  broken). `left` is `true` when the node wrote the record (`false` when the node was
  already excluded or the town number had no town). `announced` is `true` when a neighbor was online while the node
  wrote the record. If the node does not write the record (409 `busy`, 500 `internal`), the node does not change the
  town number.
- 409 `busy` for the primary town when its key comes from `--key` or `MESHTOWN_KEY`. In this case, restart the node
  without the flag or the variable.
- The node only sets a broken town number aside: 200 `{"left":false,"announced":false,"nets":[…]}` plus an empty member list (`"members":[]`, zero counts).

**`POST …/network/join` and `…/network/create`** act on the town number in the URL path. A town number that already
works with a town refuses a different town: the answer is 409 `network_present` (`this tab already has a town: leave it
first, or add a town`). The node writes nothing and does not spend the invite. `create` always refuses such a
town number, and `join` accepts the own town of the town number.

If another town number already works with the town, the answer is 409 `net_already_added` with the field `slot`: the id
of that town number. A town number without a town accepts `keep_ports` and ignores it.

### 1.12 Members: `GET {base}/members` and the member actions

This section is in `WEB-API-members.md`: the member list, the member actions and their refusals.
