# Node settings file on disk

This document explains where the file is, how the node reads it at startup, and which source wins: the file or the
command line. It also explains how the node rewrites the file when the page changes settings. `WEB-API.md` describes
the config structure, the field types and the transport between the page and the node: see section 2
"Config schema" and sections 1.6–1.7.

**One schema for both documents.** The file stores the same `config` object that the page gets from
`GET /api/config` and sends in `PUT /api/config`. The node converts nothing: it reads the file as `config` and
writes `config` as the file. `WEB-API.md` describes the schema fields. This document describes the rules for the
file.

## 1. Where the file lives

The node looks next to the binary first, then in the standard location of the computer. It creates a new settings
file in the standard location. The first rule that applies wins:

| № | Rule | Path |
|---|---|---|
| 1 | flag `--config <path>` | as given |
| 2 | variable `MESHTOWN_CONFIG` | as given |
| 3 | **next to the binary** | `<binary directory>/config.json` |
| 4 | Windows | `%APPDATA%\meshtown\config.json` |
| 4 | macOS | `~/Library/Application Support/meshtown/config.json` |
| 4 | Linux, uid 0 (a service on a router) | `/etc/meshtown/config.json` |
| 4 | Linux, uid 0, binary in `/opt/bin` (Entware) | `/opt/etc/meshtown/config.json` |
| 4 | Linux, regular user | `$XDG_CONFIG_HOME/meshtown/config.json`, otherwise `~/.config/meshtown/config.json` |

Notes:

- **Entware routers** (for example Keenetic) keep the root file system read-only and install programs
  under `/opt`. Entware is a package system for such routers. A root process whose binary is in `/opt/bin`
  therefore uses `/opt/etc/meshtown/`, not `/etc/meshtown/`. A command that you type in a shell then finds the same
  settings as the service.
- **A file next to the binary is portable mode** (a flash drive, a directory on a router). The node looks for this
  file first, so a portable copy always takes priority over a copy installed in the system.
- **The node creates a new settings file only in the standard location** (rule 4), even if the binary's
  directory is writable. To make a portable file, put `config.json` next to the program. With `--config`, the node
  creates the file at that path.
- **The state directory is the directory that holds `config.json`.** There is no separate setting for it.
- If the directory does not exist, the node creates it with the file (`mkdir -p`, mode `0700` on Unix).
- The node prints the chosen path as the first startup line (`config: <path> (read)`) and gives it to the page
  in `config.file.path` (section 5). `meshtown config path` prints the same path and starts nothing.

### 1.1 What is in the state directory

```
<state directory>/
  config.json                    settings, town key and node secret, mode 0600 — this document
  web-token                      permanent web page token, mode 0600 (`core/web_gui`); read by the tray and scripts
  web-password                   the page's password hash, mode 0600; no file — no password (section 8.2)
  web-access-chosen              empty file: the owner has chosen `web.access`; no file — the node warns at start (section 8.1)
  peers-cache-<network id>.json  last working town members' addresses (one file per town), mode 0600; auxiliary, can be deleted
  dht-nodes.txt                  DHT nodes this node knew, read at start next to the bootstrap nodes, written every few minutes and on stop, mode 0600; auxiliary, can be deleted; one file per town
  peer-names.json                last known town members' names, mode 0600; auxiliary, can be deleted
  config.json.bad-<date-time>    an unreadable config, set aside before being overwritten
  config.json.lock               empty write lock (section 6)
  exit-traffic.json              bytes through the exit in the last 7 days
  shadowsocks.json               phone keys (see "Shadowsocks keys file")
  replica/                       signed records of the town and the site list
  nets/                          extra towns (section 9)
```

- **`config.json` is a secret file.** It holds the town key and the node secret, so it needs mode `0600` and the
  directory needs `0700`. The file gives access to the whole town and lets someone impersonate this node.
- **There is no separate node identity file.** `config.json` stores the secret (section 4). The node does not use
  the old `node-<network tag>.key` files, one for each town.
- **The page token** is a separate file, not a config field. The page reads and rewrites the whole config and must
  not receive the token. The "Replace" button changes the token without the settings. The web server creates the
  file.

## 2. Priorities: the command line overrides the file

The node takes each field by the rule **default → file → command line**, per field, not per document:
`--socks-port 1081` overrides only `socks.port`; the other file fields stay in force.

- **"Set on the command line" means a person typed the flag.** A default value of a flag does not count.
- **A flag does not change the file.** It acts on the current run only. After a restart without the flag, the file
  value applies.
- **The page shows overrides.** The node lists the fields that the command line overrides in `cli_overrides`
  (section 5). The page shows the effective value and notes "set at startup". Settings
  **allows saving**, but some controls on other tabs are disabled. The node writes the saved value to the file, and
  the value takes effect at the next start without the flag. The page does not block an edit that has no effect now, because a person may configure the node
  for the future. The page tells the person about the override.
- **Three environment variables exist**: `MESHTOWN_CONFIG`, `MESHTOWN_KEY` and `MESHTOWN_INVITE` (for
  `run --invite`). There is no per-field layer, because the page cannot show it clearly. `MESHTOWN_KEY` counts as set
  explicitly, like a flag. A key of another town does not override the file key: it adds that town to this computer
  (section 9). `meshtown join <key>` stores the town key.
- **`config set <path> <value>`** and **`run --set <path>=<value>`** change a stored field from the command line.
  - `config set` writes one field through the running node (`PUT /api/config`, same checks and rules as the page)
    or, when no node runs, straight into the file by the rules of section 6.
  - `run --set` changes the field for this run only. The node does not change the file and lists the path in
    `cli_overrides`.
  - Both take any stored field except `network.key` and the read-only ones. The file rules set the allowed range.
  - A running node refuses `config set` for a file-only field: stop the node first.
  - `config get [<path>]` shows the values.
- **`--no-config`** works on defaults and flags. It does not read or write the file. Use it for tests and to check
  if the config causes a problem.

## 3. Config field ↔ command-line flag

The fields come from the table `FIELDS` (`core/config/config_file/fields/table.rs`). The table order is the key order
in the written file. It also sets which fields the page can change and which need a restart.

In the column "Flag", `access …` and `vpn …` are `meshtown` commands. In the column "Applies", "restart" means after
the node restarts, and "file only" means that you edit the file: the page cannot change the field.

| Config path | Flag | Default | Value and limits | Applies | Notes |
|---|---|---|---|---|---|
| `network.key` | `--key`, `MESHTOWN_KEY` | — | non-empty string | `join`, `create` | section 4 |
| `node.name` | — | two pool words | string, 1–64 characters | at once | chosen at first start |
| `exit.enabled` | `--exit`, `--no-exit` | `true` (`false` on Android and iOS) | boolean | at once |  |
| `exit.max_streams` | — | `0` (auto) | 0…100000 | at once | open-stream ceiling, see below |
| `exit.stream_window_kib` | — | `0` (auto) | 0…65536 | new streams | see below |
| `exit.interface` | — | `null` (any) | name, 1–64 bytes, or `null` | new connections | see "Exit through another VPN" |
| `exit.internal_net` | — | `[]` (off) | up to 64 entries, up to 253 characters | new connections | see below |
| `node.memory_warn_mib` | — | `400` (auto) | 0…1048576, `0` = off | restart, file only | memory guard, see below |
| `node.memory_exit_mib` | — | `900` | 0…1048576, `0` = off | restart, file only | see below |
| `node.recv_window_fixed_kib` | — | `0` (auto) | 0…65536 | restart | see below |
| `node.recv_budget_mib` | — | `0` (auto) | 0…65536 | restart | see below |
| `socks.enabled` | `--socks`, `--no-socks` | `true` | boolean | restart | local proxy |
| `socks.port` | `--socks-port` | 1080 | 1024…65535 | restart |  |
| `socks.access` | `--socks-access`, `access proxy` | `"localhost"` | `"localhost"` or `"localnet"` | restart | this computer only, or also the local network |
| `socks.ifaces` | `access ifaces` | `[]` (automatic) | up to 64 names, `["*"]` = no limit | restart | interfaces where the proxy accepts clients |
| `socks.strict` | — | `false` | boolean | at once | see below |
| `proxy.net` | — | `main` | `main` or a town id | at once | which town's exit the local proxy uses |
| `checks.enabled` | — | `true` | boolean | at once | site checks |
| `checks.interval_sec` | — | 900 | 30…86400 | at once |  |
| `checks.doh_server` | — | `1.1.1.1:443` | `address:port` | restart | DNS over HTTPS server |
| `checks.provider_dns` | — | `null` | `address:port` or `null` | restart |  |
| `checks.geo_markers` | — | `[]` | up to 32 phrases, up to 64 characters | restart, file only | see below |
| `probe.interval_sec` | — | 300 | 5…86400 | at once |  |
| `probe.full_cycle` | — | `false` | boolean | restart, file only | 1 MiB probe to all nodes, else only to the chosen exit |
| `route.exits` | — | `[]` | up to 64 node ids, no repeats | at once | chosen exits |
| `route.country` | — | `null` | a country code of two letters, or `null` | at once | see below |
| `ports.published` | — | `[]` | up to 64 `{port, proto, name, for}` | at once | see below |
| `ports.devices` | — | `[]` | up to 64 `{port, proto, name, address, for}` | at once | see below |
| `ports.sites` | — | `[]` | up to 64 `{name, ports, for}` | at once | see below |
| `ports.used_sites` | — | `[]` | up to 64 `{node, name}` | at once | see below |
| `ports.opened` | — | `[]` | up to 64 `{node, port, proto, local}` | at once | `proto` as above |
| `web.enabled` | — | `true` | boolean | restart, file only | the page itself |
| `web.port` | `--web-port` | 7777 | 1024…65535 | restart, file only | page port |
| `web.access` | `access page` | `"localnet"` | `"localhost"` or `"localnet"` | at once | section 8.1 |
| `web.ifaces` | `access ifaces` | `[]` (automatic) | as `socks.ifaces` | at once | a list that shuts out your connection gives 422 |
| `log.ring_lines` | — | 2000 | 200…20000 | at once | log lines kept in memory |
| `log.readers` | — | `null` (nobody) | `null`, `"all"` or up to 64 node ids | at once | see below |
| `autostart.enabled` | — | `false` | boolean | on page save | section 4 |
| `tunnel.enabled` | `vpn on`, `vpn off` | `false` | boolean | at once | virtual network mode, section 4 |
| `tunnel.apps` | `vpn apps` | `[]` | up to 64 entries, up to 260 characters | at once, for new connections | section 4 |
| `tunnel.apps_mode` | `vpn apps` | `"all"` | `"all"` or `"selected"` | at once, for new connections | section 4 |
| `shadowsocks.enabled` | — | `false` | boolean | restart | phone entrance |
| `shadowsocks.port` | — | 8388 | 1024…65535 | restart |  |
| `shadowsocks.endpoint` | — | `""` (not set) | `host:port` or `""` | restart | address in a phone link |
| `net.transports` | — | `["hyper"]` | list | restart, file only | section 8.3 |
| `net.discovery` | — | `["invite","cache","hyperdht"]` | list | restart, file only | section 8.3 |
| `net.sync` | — | `"mesh"` | string | restart, file only | section 8.3 |
| `net.relay` | — | `"network"` | `"network"` or `"off"` | restart | section 8.3 |

`network.key` is the only file field that is not in the page document (section 4). There is no default key. If you
give no flag and the file has no key, the node starts without a town. The computed fields `network.label`,
`network.masked`, `autostart.available`, `autostart.reason`, `tunnel.available` and `tunnel.reason` are read only.

### Memory and stream limits

"Auto" means that the node chooses by computer memory. "Small" is 128 MiB or less, "middle" is 512 MiB or less.

- `exit.max_streams`: the open-stream ceiling for the whole process. Auto: 20 on small, 2000 on middle, 200
  otherwise. On middle with `node.memory_warn_mib` at `0`, auto is 150.
  - A stream counts from its start, before the node reads its request. A request must arrive in 5 seconds.
  - Above the ceiling, the node refuses a new stream as busy, and clients try another exit.
  - At four fifths of the ceiling, a member that is alone gets no more places. Several members get equal parts.
  - At four fifths of `node.memory_warn_mib`, a member with more than an equal part gets no more. This rule never
    lowers a member's part below its part of a ceiling of 20.
  - The node does not cut open streams.
- `exit.stream_window_kib`: KiB of site-to-client data that an exit stream may have unacknowledged. Auto: 128 on
  small, off otherwise. Non-zero values below 64 count as 64. A smaller value saves router memory and caps one
  download at about window ÷ round-trip time. Above about 4096, the window saves no memory.
- `node.memory_warn_mib`: the memory guard threshold. The default `400` means auto: 24 on small, 64 on middle, 400
  otherwise. So an explicit 400 on a computer with 512 MiB or less also counts as auto.
  - On such computers, the exit also refuses new streams near this value.
  - Above 512 MiB with the default 400, only the stream limit refuses.
- `node.memory_exit_mib`: the memory guard exit threshold. When both thresholds are non-zero, this one must not be
  below the warning one. The node raises a lower file value to 900 or the warning value, whichever is larger.
- `node.recv_window_fixed_kib`: the fixed window of one stream. At `0`, the window grows by itself up to 4096 KiB.
  A value above `0` keeps the window at this size and sets no memory budget. A stream cannot carry more than window
  ÷ round-trip time, so a small window slows long paths. The retired key `node.recv_window_kib` is ignored.
- `node.recv_budget_mib`: soft cap on the unread data of all streams together. Auto: 1/16 of RAM, 2…8 MiB (8 MiB
  when the RAM is unknown). Each town has its own budget. It is used only when the fixed window is `0`.
- The start-up memory line names the receive window values in force.

### Other fields

- `route.country`: a connection can use any exit of this country that is online. The node tries the exits of
  `route.exits` first. Then it tries the exits of the country: first the one that opened the last connection, then
  the lowest delay. If no exit in the country is online, the node refuses the connection (with `socks.strict`
  `false`, it connects directly). An open connection stays when its exit leaves the network. The node writes the
  code in capital letters. `XX` is not a country.
- `socks.strict`: when `false`, the auto-config (PAC) file ends the route of ordinary sites with `DIRECT`, so sites
  open while the node is stopped. When `true`, they do not open. The node then also refuses a request that needs an
  offline exit.
- `exit.internal_net`: a site (`wiki.corp.example`, `*.corp.example`) or an IPv4 range inside 10/8, 172.16/12 or
  192.168/16 (`10.20.0.0/16`, `10.20.1.5`). The exit resolves a listed site with the system resolver, not DoH, and connects
  to an address inside a listed range. Other private addresses stay forbidden. Every member that uses the exit can open
  these sites and ranges. A phone with phone access on such a member's node can open the sites by name, also without "Town
  access".
- `ports.*`: `proto` is `"tcp"` by default and written only for UDP. `for` is `"all"` or a list of node ids.
  - `ports.published` and `ports.devices` share unique `(proto, port)` pairs; the `ports.published` row wins.
    `address` is a private IPv4 address with a port.
  - A site `name` is a lower-case ASCII host name, unique, and has 1 to 16 TCP `ports`. It is not an IP address,
    `localhost`, `meshtown` or a name below them.
  - A bad item drops the whole list. In `ports.used_sites`, `node` is the full id of the host.
- `log.readers`: the members who may read the log of this node over `meshtown/log/1`. A change of the town key clears
  it. A value from `--set` applies in every town.

### Exit through another VPN

`exit.interface` makes the node send the connections that it opens for other members only through the named
interface, for example another VPN (`"wg0"`, `"utun4"`).

- The binding covers TCP connections to sites, UDP sessions and the exit's own DNS queries.
- It does not cover links between nodes, site checks and the direct local proxy: they use the regular routing table.
- If the interface is missing, down or cannot be bound, the exit refuses the connection (reply code 8). The exit
  does not use the regular internet connection, so no data leaks.
- On Linux kernels before 5.7 the binding needs the `CAP_NET_RAW` capability.

### `checks.geo_markers`

- Extra phrases that mark a "not available in your region" page. The domain check adds them to the built-in phrases
  `not available in your`, `unavailable in your country` and `geo-restricted`.
- Matching ignores case (full Unicode lowercasing), so a phrase in any script works.
- The node trims phrases and drops empty ones and repeats. If the list or a phrase is too long, or an item is not a
  string, the node rejects the whole key and keeps the empty list. The error names `checks.geo_markers`.
- Example: `"checks": { "geo_markers": ["not offered in your area", "service unavailable here"] }`.

The file does not store these flags: `--invite` (a one-time join), `--block-site` (debug) and `--site`. `--site`
adds a domain to the node's own list in `replica/domains.bin`, which the node does not send to other members.

Flags come in pairs (`--socks`, `--no-socks`), so one run can override the file both ways. The last one wins.

The node still accepts an old `transport.mode` key and ignores it. The log shows `deprecated fields ignored and dropped on the next write: transport.mode`, and the key disappears at the next write.

## 4. File format

```json
{
  "rev": 8,
  "saved_at": "2026-09-24T19:41:07Z",
  "identity": { "secret": "<node secret, 32 bytes in base64>" },
  "config": {
    "version": 1,
    "node":      { "name": "finch-unwary" },
    "network":   { "key": "our-gaming-room--aliens-congested-4dd5mwxvn77e6pptnnw01-glbdthzco34lodbfmhh6knwjvto4c7fqz6irhnyn367juokngaya" },
    "exit":      { "enabled": true, "max_streams": 0, "interface": "wg0" },
    "socks":     { "enabled": true, "port": 1080, "strict": false },
    "checks":    { "enabled": true, "interval_sec": 900,
                   "doh_server": "1.1.1.1:443", "provider_dns": null },
    "probe":     { "interval_sec": 300, "full_cycle": false },
    "route":     { "exits": [], "country": null },
    "ports":     { "published": [], "opened": [] },
    "web":       { "enabled": true, "port": 7777, "access": "localnet" },
    "log":       { "ring_lines": 2000 },
    "shadowsocks": { "enabled": false, "port": 8388, "endpoint": "" }
  }
}
```

- **`config` is the body of `PUT /api/config` plus one field: `network.key`.** Apart from the key, the match is
  complete, field for field, with no conversion in either direction.
- **The node secret is in the envelope, next to `config`, not inside it.** The envelope is the file's
  outer object, the object that holds `config`. The page gets the whole document in `GET /api/config`, and the document may
  become a backup file. The secret must reach neither of them. If you restore a backup on a second computer, two
  nodes have one identity, and the town cannot distinguish them. One rule replaces an exception list: **the page
  sees only `config`, the node reads the whole file**.
- **One town, one file, one identity.** A node identity belongs to one town. One file holds the town key and the
  secret together, so two towns on one computer never share an identifier. A second town needs a second settings
  file (`--config`).
- **The node name is a setting, not identity**, so it is inside `config`. A person may change it, including to any
  Unicode text. The node chooses a name at the first start. After that, the name is in the file like any other
  setting, and the page can change it.
- **`network.key` is only in the file.** The page never receives it. `GET /api/config` does not contain it,
  `PUT /api/config` ignores it, and the page sees `network.label` and `network.masked`. The page gets the whole town
  key only when you click "Show" on the "Town key" card (`GET /api/network/key`). Otherwise the key would be in
  every `/api/config` reply, in the tab history and in debug dumps. Two actions change it, `POST /api/network/join` and `/create`. They write this file,
  so they **raise `rev`**.
- **The whole file is secret because of the key.** Use mode `0600` for the file and `0700` for the directory. A
  future backup download will need a warning. The settings export goes through the API and contains no key, so a
  copy restores the settings but not the town.
- **`version` is one, inside `config`** (as in `WEB-API.md`, section 2). The envelope has no second version: two
  version numbers in one file always diverge.
- **`rev`** is the config revision, the same as in `GET /api/config`. The node stores it in the file, not in
  memory. If it were in memory, a restart would reset the counter. A tab that was open before the restart could
  then overwrite other tabs' edits without getting `stale_rev`. It grows by 1 on every successful write.
- **`saved_at`** is UTC, ISO-8601, for humans only; the node does not parse it.
- **"Read only" is about the page, not the file.** The node computes these fields and does not store them:
  `network.label` and `network.masked` (from the town key), `autostart.available` and `autostart.reason`
  (build and system state), `tunnel.available` and `tunnel.reason` (build flags). The node does not save them on
  write, and it ignores them on read without a warning, so "read only" never rejects a document.
- **`web.enabled` is in `read_only` but stored in the file.** The page does not change it (a page that turned
  itself off could not turn itself back on), yet it is a setting. It has no flag: edit the file by hand while the
  node is stopped. The node must not drop it on write, because you configure a node without a screen, for example on
  a router, in this way.
- **`tunnel.enabled` is in the file** (off by default). It stores the state that the person wants. A change turns
  virtual network mode on or off, and a start with `true` turns it on.
  - If `tunnel.available` is `false`, the node rejects enabling with the code `not_available`.
  - A write that names `tunnel.enabled: true` starts the tunnel again, also without a change. Use it after a failed
    start.
- **`tunnel.apps` is in the file**: the applications whose traffic goes into the mesh when `tunnel.apps_mode` is
  `selected`. An entry is an executable name (`chrome.exe`) or a full path; names match without regard to case. The
  helper reads the list when it starts. If one request sets both `tunnel.apps` and `tunnel.enabled`, the node starts
  with the new list.
- **`tunnel.apps_mode` is in the file.** With `all`, every application goes through virtual network mode, and the
  stored list stays for later. With `selected`, only the listed applications go through.
  - `selected` with an empty list turns nothing on: `tunnel.enabled: true` stays, and the mode stays off.
  - A file without the key reads a non-empty `tunnel.apps` as `selected`, else `all`. The next write adds the key.
  - A wrong value is a field error and means `all`.
- **`autostart.enabled` is in the file.** It stores the last choice made on the page. The file value alone never
  creates or removes the login entry; only a save from the page does. The page shows the value read from the system.

## 5. Reading at startup and what the page sees

| What is on disk | What the node does | `config.file.state` |
|---|---|---|
| no file | takes defaults, **creates a file with defaults** | `created` |
| the file is readable, the document parsed | takes values from the file | `ok` |
| the file is unreadable (permissions, busy) | defaults + flags, **does not touch the file** | `unreadable` |
| JSON did not parse | same | `invalid` |
| `config.version` is greater than the known one | same | `invalid` |
| a single field is out of range or of the wrong type | **that field** gets the default, the rest come from the file | `ok`, the list in `field_errors` |

Two rules explain this:

- **A damaged file does not stop the node.** The node serves the page itself. If a bad config stopped the node,
  nothing could fix the settings. A read error is a log warning and a line on the page, not a refusal to start.
- **One bad field does not cancel the whole file.** For `PUT /api/config`, the node rejects the whole document,
  because the page sent it and someone can fix it. Someone can edit the file by hand, or an older version can read a
  file that a newer version wrote. Losing all settings because of one field is not acceptable.

**The node reads its identity from the same file in the same pass.** The secret is in the envelope
(`identity.secret`, section 4), so the node needs no separate read. There are three cases:

- **No secret in the file** (first start, or a file from an old version): the node generates a secret. The node
  writes it on the first write and keeps it.
- **The secret did not parse** (not base64, wrong length): the rule from the table above applies. The node takes a
  new secret and adds a line to `field_errors`. The node's identity changes, so the page must say so in words,
  not with an icon. For the town, this is a different node.
- **The file is read-only** (for example on a router): the node **works** with a temporary identity that is new on
  every start. The node says so in the log and on the page. The node must still start. Otherwise a router node would
  never start.

**The first start creates a file with defaults, not flag values.** Otherwise a flag that the person types once for a
trial would become a permanent setting, and the person would not know that the node wrote it. The page shows flag
values as `cli_overrides`, and the person decides whether to save them. To store a flag value, run
`config set <path> <value>` (section 2). Once the file matches the flag, the page shows no "set at
startup" note for that field.

### 5.1 What is added to the `GET`/`PUT /api/config` replies

The replies have two fields in addition to the fields that `WEB-API.md`, sections 1.6–1.7, describe:

```json
{
  "rev": 8,
  "config": { "…": "document" },
  "read_only": ["…"],
  "restart_fields": ["…"],
  "restart_pending": [],
  "cli_overrides": ["socks.port"],
  "file": {
    "path": "/Users/example/Library/Application Support/meshtown/config.json",
    "state": "ok",
    "writable": true,
    "message": null,
    "field_errors": [
      { "path": "socks.port", "message": "port 80 in the file is busy; default 1080 used" }
    ]
  }
}
```

- `cli_overrides` lists the fields that the person set with flags. The node does **not** write these fields to the
  file. The page notes "set at startup" for them. Your edit takes effect after a start without the flag.
  A key of another town from `--key` or
  `MESHTOWN_KEY` is not an override: it adds that town (section 9).
- `file.state` is `ok` | `created` | `unreadable` | `invalid`; `message` is English text from the node.
- `file.writable: false` means the directory is read-only (a router image, a write-protected flash drive). The page
  shows the settings and disables "Save" **before** the person presses it, not after the node refuses the save.
- `field_errors` lists the fields that the node could not read from the file. The page shows them once, in a strip
  above the form, and removes the strip after the first successful save.

## 6. Writing

The file is written in these cases:

1. a successful `PUT /api/config`;
2. the first start when there is no file, with **defaults** and no flag values;
3. `config set`, `access` and `vpn` commands when no node runs (section 2);
4. `POST /api/network/join` and `/create`: they change `network.key`, which is in this file, so they raise
   `rev` like a settings save.

Other actions (`/api/actions/*`) do not touch the file.

The node writes in this order. Steps 1–5 run under an exclusive lock on an empty `config.json.lock` file next to the
settings file. The writing process holds the lock. The lock file is safe to delete.

1. **Re-read the file from disk.** If `rev` on disk differs from the revision in memory, someone edited the file
   outside the node. Reply 409 `stale_rev` with the document **from disk**. Do not write anything. The page
   already handles this state (a second tab).
2. Build the new document from the accepted fields. Do not save the fields that the node computes (section 4). Set
   `rev` to the old value plus 1. Set `saved_at` to the current time.
3. Write a temporary file `config.json.tmp-<pid>-<n>` **in the same directory**, because a rename across a file
   system boundary is not atomic. Then run `fsync` on the file.
4. On Unix, set mode `0600` before the rename, not after. On Windows, do not set permissions: the file takes them
   from the directory.
5. Rename the temporary file over `config.json` (on Windows, use `ReplaceFileW`). Then run `fsync` on the directory.
   If you skip this step, on ext4 a power loss can undo the rename. A router node must expect a power loss.
6. Only after a successful rename, apply the settings in memory. Then reply 200.

**If the write fails, the node applies nothing.** The node replies 500 `config_write_failed` with the path and the
reason, and `rev` does not grow. Applying without saving would be worse. The node would then differ from its own
file, and a restart would return the settings to their old values without a warning.

**The node renames a damaged file before it overwrites the file.** If the node started with `state: invalid` or
`unreadable` and the person presses "Save", the node first renames the existing file to
`config.json.bad-<date-time>`. Then the node writes the new file. The page warns about this before it sends the save
request.

**Manual edit while the node runs.** The file belongs to the node while it runs. A hand edit takes effect at the
next start, and a page save before that start overwrites the hand edit. The `rev` check catches only a hand edit
that changed `rev`. The node does not protect against this loss. To change a running node's settings, use the
page.

## 7. What is not in the settings file

| What | Where it is | Why not here |
|---|---|---|
| page password | the `web-password` file next to it (section 8.2) | the node gives the config to the page through `GET /api/config`, and the node must not give the password hash to the page or put it in a backup |
| page token | the `web-token` file next to it | the page rewrites the whole config and must not receive the token; the "New token" button changes it, not a setting |
| node secret | in the **envelope** of the same file, next to `config` (section 4) | identity, not a setting. The node does not give it to the page or put it in a backup. Otherwise a copy would put one identity on two computers |
| domain list | the node's own document (`replica/`), without reconciliation | the node's personal list, not a config field |
| `blocked_domains` | only the flag `--block-site` | debugging |

**The town key is in the config**, and there is no separate `network-key` file. With no key in the file, flag or
variable, the node starts without a town. On "Home" the page then shows "You haven't joined a town yet" with the
buttons "Join with an invite" and "Create a new town".

## 8. Versions and unknown fields

- `config.version` is exactly 1 today.
- **A known-version field missing from the file** gets the default from the table in section 3, and the next write
  completes the file. This is how a node update reads an old file.
- **The node ignores an unknown field inside a known version** and writes one log line. The field **disappears on
  the next write**, because the node writes only the fields it knows. If you go back to an old binary after a newer
  one has run, you lose the settings that the newer one added. This is deliberate: the file keeps no unknown fields
  for a return to an old version.
- **`version` greater than the known one**: the node does not read the file and does **not overwrite** it until the
  person saves from the page (section 5). So a return to an older version does not remove the settings without a
  warning.
- If a new version changes a field's meaning, the node needs a separate migration. The migration reads the old
  version, writes the new version, and keeps the previous file under the name `config.json.v<old>-<date>`. There are
  no such migrations now.

### 8.1 The `web.access` field

`web.access` is the optional string `"localhost"` or `"localnet"`. It sets who may open the node's
settings page:

- `localhost`: only this computer.
- `localnet`: also devices on the local network (private addresses `10/8`, `172.16/12`, `192.168/16`,
  `169.254/16`). The page listens on `127.0.0.1` and on the private addresses of the networks that `web.ifaces`
  lets in, never on public addresses.

This field does not affect the town or its traffic.

- A missing field means `localnet`. This follows the rule above for missing known-version fields: `config.version`
  does not grow, there is no migration, and the nearest write completes the file.
- Any other value (a typo, not a string) is a field error: the default replaces it and the error goes to
  `field_errors`.
- Change it from the page (`PUT /api/config`) or with `meshtown access page localhost|localnet`. On a stopped
  node, the command writes the file itself.
- Both ways also write the empty file `web-access-chosen` next to `web-token`. Until this file exists, the node
  writes two warning lines at start, and the page on this computer shows a banner.

### 8.2 The `web-password` file

The file is in the state directory next to `web-token`, not in `config.json`. Its mode is `0600` (Windows does
not check permissions). The node writes it through a temporary file `.web-password.tmp-<pid>` and a rename.
It holds one line of JSON:

```json
{"version":1,"alg":"pbkdf2-sha256","iterations":600000,"salt":"<base64, 16 bytes>","hash":"<base64, 32 bytes>","set_at":1790000000}
```

- `version` is 1 today. `alg` is `pbkdf2-sha256` (PBKDF2-HMAC-SHA256 from the `ring` crypto library, which the
  project already uses). `iterations` is the number of hash repetitions. `salt` is a random salt. `hash` is the
  result. `set_at` is the time of the last password change, in Unix seconds.
- The file does not store the password, and the node does not keep it in memory. The node re-reads the file on every
  sign-in and state request. So `meshtown password reset` takes effect on a running node at once. On a stopped node,
  the command deletes the file.
- **No file means no password**: sign-in is by token only, and the first sign-in through a temporary-token link
  requires setting a password.
- **An unreadable file** counts as "no password" too. Sign-in is by token only. Once per run, the node writes
  "password file is unreadable (reason): sign-in by token only" to the log. The node does not delete the file. A new
  password overwrites it. A file is unreadable when it has any of these:
  - not JSON of this format, `version` other than 1, or an unknown `alg`;
  - `iterations` outside the allowed range (zero or more than 10,000,000);
  - a salt or hash of the wrong size;
  - a size over 4 KiB, or permissions wider than `0600`.
- A successful sign-in with `iterations` below the current constant (600,000) rehashes the password and rewrites the
  file. A rewrite error goes to the log, and the sign-in still succeeds.
- Password length is 8–256 characters. The bound applies on write, not on read.

### 8.3 The `net` section (choice of network stack)

This section is optional. It sets which network stack the node uses. A missing section or field means the
build default.

- `transports` is the list of ways to deliver packets between nodes. The list must not be empty and must not repeat
  a name. The allowed value is `["hyper"]` (default). `"mem"` is for tests only, and `config.json` does not accept
  it.
- `discovery` is how the node learns the IP addresses of other nodes. The value is a non-empty list of `invite`,
  `cache` and `hyperdht`, without repeats. The default is `["invite","cache","hyperdht"]`.
- `sync` is how the node exchanges the town's shared state. The string `"mesh"` (default) means that the node
  keeps its own topic membership, which it sends over all its connections (flooding), and its own records. The
  author signs each record, the node reconciles the records with other nodes, and the node stores them as files in
  the `replica/` directory. `"mem"` is for tests only, and `config.json` does not accept it.
- `relay`: relaying inside the town. `"network"` (default) lets the node reach a member through another member of
  the same town. It also lets the node serve as such a relay. A relay pairs only members of its own town.
  - Every node serves as a relay, unless it is behind a NAT with random port mapping. A public node advertises its
    IP address. A node behind a NAT with stable ports advertises only its key.
  - `"off"` does neither.
  - A change needs a node restart. If you save the change through the settings API, the API lists the field as
    waiting for a restart.
- If a field has an error (wrong type, empty list, repeated name, unknown name, or a name that is not built in), the
  node logs a warning and uses the default for the whole field. The node still starts. The node logs an unknown key
  in `net`, as it does for every section.
- There is no command-line flag, and the page neither shows nor edits the section. `PUT /api/config` stores it and
  rejects a wrong value like any field error. A restart applies changes.
- **Where the section is.** Like the other sections, `net` is inside the `"config"` field of the file, for example
  `{"config": {…, "net": {"sync": "mesh"}}}`. If the section is at the top level, the node skips it, writes the line
  "unknown fields … net" to the log, and does not change the choice.
- **The node writes only differences from the build default.** The node does not write a field that equals the
  default. If all four fields equal the default, the node writes no section. A written value must not freeze a
  future change of the default. This is an exception to the rule in section 8 that the next write completes the
  file. An old binary loses the `net` section on write (section 8, unknown field).

## 9. Extra town files

Besides the main town, the node can run more towns in the same process. Each extra town has a town number (the
town's number in this node's list) and keeps its own settings file in a folder beside the main one:

```
<state directory>/config.json              the main town and the process settings
<state directory>/nets/<id>/config.json    one extra town
```

`<id>` is six characters from `a-z` and `2-7`. The node skips a folder whose name is not such an id, and it skips a
folder without `config.json`. The node reads `nets/` at startup, only when it uses the main settings file
(`--no-config` reads nothing).

- **Envelope.** The envelope has the same fields as the main file (`rev`, `saved_at`, `identity.secret`,
  `config.version`) and one more field, `created_unix`: the time when the node created the extra town. Extra towns
  start in the order of `(created_unix, id)`. If `created_unix` is missing, the node uses 0. If its value is not a
  number, the node uses 0 and adds a field error.
- **Only town settings.** `config` holds the town rows (for example the town key, node name, transport, exit,
  routes, ports, checks and `log.readers`) and nothing else. Every extra town has its own identity secret and its own
  files beside it (peer cache, peer names, replica).
- **The node ignores process keys.** `exit.max_streams`, `exit.stream_window_kib`, `socks.*`, `proxy.*`, `web.*`,
  `log.ring_lines`, `node.memory_*`, `node.recv_*`, `autostart.*`, `tunnel.*` and `shadowsocks.*` always come from
  the main file. If
  an extra town's file contains such keys (for example a copy of the main file), this is not an error. The node
  writes one log line that names the keys, and the keys disappear on the next write.
- **Command-line flags** for one town (for example `--key` and `--exit`) apply to the main town only. Flags for the
  process (SOCKS, the page port) apply to all towns.
- **One proxy entrance per process.** All towns share the SOCKS/HTTP entrance, so `socks.*` applies to the whole
  process. `proxy.net` chooses the town whose exit the entrance uses (see "Several towns on one node" in USAGE.md).
- **An extra town that cannot start** gets the log line `net slot <id> not started: <reason>`. The node never
  deletes or rewrites its folder for that reason. The reason is one of these: the file is missing, unreadable or
  invalid; its version is newer than this build knows; it has no `network.key`; it holds the same town as another town that
  runs; or the process already has 8 towns (the main town always counts).
- **Left towns.** When the person leaves a town, the node does not delete it. The node renames the folder to
  `nets/left-<id>-<UTC time>/` (for the main town, `nets/left-main-<UTC time>/` with a copy of its `config.json`
  and cache files). The node never starts a folder named `left-*` and never reuses its name as an id. The folder still
  holds the town key and the node secret of that town. To delete them, delete the folder.
- **Return to an older version.** An older build does not read `nets/`. It runs the main town as before and does
  not change the extra towns' files. After the next upgrade, the extra towns start again.

## Shadowsocks keys file

The file `shadowsocks.json` lies next to `web-token`, with mode `0600`. It holds one key for each phone:

```json
{ "version": 1, "keys": [ { "name": "phone-1", "psk": "<16 bytes in base64>", "created_at": 1700000000, "member": false } ] }
```

`member` is the "Town access" switch of the phone; without the field, it is off. [PHONE-ACCESS.md](PHONE-ACCESS.md) describes phone access.
The method is `2022-blake3-aes-128-gcm`. A name has 1 to 32 characters, no control characters, and no repeat.
The file holds up to 64 keys and up to 64 KiB. A missing file is an empty list. The node never writes a key to the log.
