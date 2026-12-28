# Node settings file on disk

This document explains where the file is, how the node reads it at startup, and which source wins: the file or the
command line. It also explains how the node rewrites the file when the page changes settings. `WEB-API.md` describes
the config structure, the field types and the transport between the page and the node: see section 2
"Config schema" and sections 1.6–1.7.

**One schema for both documents.** The file stores the same `config` object that the page gets from
`GET /api/config` and sends in `PUT /api/config`. The node converts nothing: it reads the file as `config` and
writes `config` as the file. `WEB-API.md` describes the schema fields. This document describes the rules for the
file.

---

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
  directory is writable. The binary may be in `/usr/bin` or `Program Files`, and the node must not leave files there.
  To make a portable file, put `config.json` next to the program, or copy it from another computer. The node reads
  it at the next start. An explicit `--config` is the exception: the node looks for the file and creates it at
  that path.
- **The state directory is the directory that holds `config.json`.** There is no separate setting for it. With
  `--config`, you choose the directory too. With a config next to the binary, the node stores the other state files
  there.
- If the directory does not exist, the node creates it with the file (`mkdir -p`, mode `0700` on Unix).
- The node prints the chosen path as the first startup line (`config: <path> (read)`) and gives it to the page
  in `config.file.path` (section 5). `meshtown config path` prints the same path and starts nothing.

### 1.1 What is in the state directory

```
<state directory>/
  config.json                    settings, network key and node secret, mode 0600 — this document
  web-token                      permanent web page token, mode 0600 (`core/web_gui`); read by the tray and scripts
  web-password                   the page's password hash, mode 0600; no file — no password (section 8.2)
  web-access-chosen              empty file: the owner has chosen `web.access`; no file — the node warns at start (section 8.1)
  peers-cache-<network id>.json  last working network members' addresses (one file per network), mode 0600; auxiliary, can be deleted
  dht-nodes.txt                  DHT nodes this node knew, read at start next to the bootstrap nodes, written every few minutes and on stop, mode 0600; auxiliary, can be deleted; one file per network slot
  peer-names.json                last known network members' names, mode 0600; auxiliary, can be deleted
  config.json.bad-<date-time>    an unreadable config, set aside before being overwritten
```

- **`config.json` is a secret file.** It holds the town key and the node secret, so it needs mode `0600` and the
  directory needs `0700`. The file gives access to the whole town and lets someone impersonate this node.
- **There is no separate node identity file.** `config.json` stores the secret (section 4). The node does not use
  the old `node-<network tag>.key` files, one for each town.
- **The page token** is a separate file, not a config field. The page reads and rewrites the whole config and must
  not receive the token. The "New token" button changes the token without the settings. The web server creates the
  file.

---

## 2. Priorities: the command line overrides the file

The node takes each field by the rule **default → file → command line**, per field, not per document:
`--socks-port 1081` overrides only `socks.port`; the other file fields stay in force.

- **"Set on the command line" means a person typed the flag**, not that the flag has a value. Half of the flags have
  `default_value_t` (`core/cli/args/`), so the code cannot tell a typed value from the default. All such flags
  become `Option<T>` without `default_value_t`, and the defaults move to one place: the table in section 3. The
  check is `ArgMatches::value_source(..) == Some(ValueSource::CommandLine)`.
- **A flag does not change the file.** It acts on the current run only. After a restart without the flag, the file
  value applies.
- **The page shows overrides.** The node lists the fields that the command line overrides in `cli_overrides`
  (section 5). The page shows the effective value and marks the field "set by a flag at startup". The page
  **allows saving**. The node writes the saved value to the file, and the value takes effect at the next start
  without the flag. The page does not block an edit that has no effect now, because a person may configure the node
  for the future. The page tells the person about the override.
- **Only two environment variables exist**, and both are about paths and the key: `MESHTOWN_CONFIG` and
  `MESHTOWN_KEY` (`core/config/config_file/overrides.rs`). There is no per-field layer, because the page cannot show
  it clearly. `MESHTOWN_KEY` counts as set explicitly, like a flag, and overrides the file key. `meshtown join <key>`
  stores the town key.
- **`config set <path> <value>`** and **`run --set <path>=<value>`** change a stored field from the command line.
  - `config set` writes one field through the running node (`PUT /api/config`, same checks and rules as the page)
    or, when no node runs, straight into the file by the rules of section 6.
  - `run --set` changes the field for this run only. The node does not change the file and lists the path in
    `cli_overrides`.
  - Both take any stored field except `network.key` and the read-only ones. The file reader checks the value, so
    the file rules set the allowed range.
  - `config get [<path>]` shows the values.
- **`--no-config`** works on defaults and flags. It does not read or write the file. Use it for tests and to check
  if the config causes a problem.

---

## 3. Config field ↔ command-line flag

The fields come from the table `config_file::fields::FIELDS` (`core/config/config_file/fields/table.rs`). It has a
row per path, with the `Mode` (live, restart with or without a prompt, edit only, read only, file only) and the
value kind. From it come:

- the lists `read_only` and `restart_fields`, and the live paths;
- the known section keys;
- file parsing and file output, and the settings' `Debug`.

The row order is the key order in the written file.

The column "Read in the node" shows where the node reads the value: `NodeConfig.settings` (type `NetSettings`),
or `NodeConfig.socks` and `NodeConfig.memory` for SOCKS and memory thresholds.

| Config path | Flag | Default | Read in the node |
|---|---|---|---|
| `network.key` | `--key`, `MESHTOWN_KEY` | — | `network_key` (`node/config.rs`) |
| `exit.enabled` | `--exit` / `--no-exit` | `true` (`false` on Android) | `settings.exit_enabled` (`core/config/config_file/net_settings.rs`) |
| `exit.max_streams` | no flag | `0` (by computer memory: 20 on ≤128 MiB, 2000 on ≤512 MiB (150 there when `node.memory_warn_mib` is `0`), 200 otherwise) | `process.exit_max_streams` (`core/config/config_file/process_settings.rs`); the open-stream ceiling for the whole process, 0…100000. Beyond it the node refuses a new stream as busy and clients try another exit. When four fifths of this ceiling are taken, a member that is alone gets no more places, and several members get an equal part each. When the memory reaches four fifths of its threshold (`node.memory_warn_mib`), a member with more than an equal part of the open streams gets no more. This memory rule never lowers the part of a member below its part of a ceiling of 20. A high `node.memory_warn_mib` lets the streams use more memory. Takes effect at once; the node does not cut open streams |
| `exit.stream_window_kib` | no flag | `0` (by computer memory: 128 on ≤128 MiB, off otherwise) | `process.exit_stream_window_kib` (`core/config/config_file/process_settings.rs`); KiB of site-to-client data an exit stream may have unacknowledged, 0…65536; non-zero values below 64 count as 64. Smaller values save router memory (above about 4096 the window no longer saves any) and cap one download at about window ÷ round-trip time. Takes effect for new streams; open streams keep their window |
| `exit.interface` | no flag | `null` (any interface) | `settings.exit_interface` (`core/config/config_file/net_settings.rs`); the interface name that exit connections use, 1–64 bytes, see "Exit through another VPN" below. Takes effect at once; open connections keep their path |
| `exit.internal_net` | no flag | `[]` (off) | `settings.exit_internal_net` (`core/config/config_file/net_settings.rs`); a list of up to 64 entries, each up to 253 characters: a site (`wiki.corp.example`, `*.corp.example`) or an IPv4 address range inside 10/8, 172.16/12 or 192.168/16 (`10.20.0.0/16`, `10.20.1.5`). The exit resolves a listed site with the system resolver, not DoH, and connects to an address inside a listed range. Other private addresses stay forbidden. Takes effect at once; open connections keep their path |
| `node.memory_warn_mib` | no flag | `400` (by computer memory: 24 on ≤128 MiB, 64 on ≤512 MiB, 400 otherwise) | `process.node_memory_warn_mib`; memory guard threshold, MiB, `0` = off. The default `400` means "by computer memory", so an explicit 400 on a computer with ≤512 MiB also counts as automatic. On such computers the exit also refuses new streams near this value; above 512 MiB with the default 400 it refuses only by the stream limit. Where this value refuses streams, members share the places only when four fifths of it or of `exit.max_streams` are taken |
| `node.memory_exit_mib` | no flag (file only) | `900` | `process.node_memory_exit_mib`; memory guard exit threshold, MiB, 0…1048576, `0` = off. When both this value and `node.memory_warn_mib` are non-zero, this value must not be below the warning value; a lower value from the file is raised to the larger of 900 and the warning value |
| `node.recv_window_fixed_kib` | no flag | `0` (the node chooses the window: it grows by itself up to 4096 KiB per stream) | `process.node_recv_window_fixed_kib`; one stream's fixed window, KiB, 0…65536. `0` = the node chooses the window. A value above `0` keeps the window at this size and sets no memory budget. A stream cannot carry more than window ÷ round-trip time, so on long paths a small window caps one transfer's speed. Takes effect after a restart; the start-up memory line names the value in force. The retired key `node.recv_window_kib` is ignored |
| `node.recv_budget_mib` | no flag | `0` (by computer memory: 1/16 of RAM, 2…8 MiB; 8 MiB when the RAM is unknown) | `process.node_recv_budget_mib`; soft cap on the unread data of all streams together, MiB, 0…65536. The limit holds for each town: every town the node joins has its own budget. Used only when `node.recv_window_fixed_kib` is `0`. Takes effect after a restart; the start-up memory line names the value in force |
| `socks.enabled` | `--socks` / `--no-socks` | `true` | `cfg.socks.enabled` (`node/config.rs`) |
| `socks.port` | `--socks-port` | 1080 | `cfg.socks.port` (`node/config.rs`) |
| `socks.access` | `--socks-access` | `"localhost"` | `process.socks_access`; `"localhost"` or `"localnet"`: who may use the local proxy, this computer only or also devices on the local network. Takes effect after a restart |
| `socks.ifaces` | no flag (command `meshtown access ifaces`) | `[]` (automatic) | `process.socks_ifaces`; the network interfaces over which the proxy accepts clients: `[]` — automatic, `["*"]` — no limit, names — only those (up to 64 names of up to 64 bytes, no repeats). Takes effect after a restart |
| `socks.strict` | no flag | `false` | `process.socks_strict`; when `false`, the auto-config (PAC) file ends the route of ordinary sites with `DIRECT`, so sites open directly while the node is stopped; when `true`, sites do not open while the node is stopped. The node also refuses a request that needs an exit that is offline when `socks.strict` is `true`. Takes effect at once |
| `proxy.net` | no flag | `main` | which town's exit the local proxy uses |
| `checks.enabled` | — | `true` | `settings.checks_enabled` (`core/config/config_file/net_settings.rs`) |
| `checks.interval_sec` | — | 900 | `settings.check_interval()` (`core/config/config_file/net_settings.rs`) |
| `checks.doh_server` | — | `1.1.1.1:443` | `settings.doh_server` (`core/config/config_file/net_settings.rs`) |
| `checks.provider_dns` | — | `null` | `settings.provider_dns` (`core/config/config_file/net_settings.rs`) |
| `checks.geo_markers` | no flag (file only) | `[]` | the domain check, see the section below |
| `probe.interval_sec` | — | 300 | `settings.probe_interval()` (`core/config/config_file/net_settings.rs`) |
| `probe.full_cycle` | — | `false` | 1 MiB in the probe round to all other nodes; when `false`, the probe sends it only to the chosen exit (`route.exits`) |
| `route.exits` | no flag | `[]` | `settings.route_exits` (`core/config/config_file/net_settings.rs`) |
| `ports.published` | no flag | `[]` (items `{port, proto, name, for}`, `proto` `"tcp"` by default, written only for UDP) | `settings.ports_published` (`core/config/config_file/net_settings.rs`) |
| `ports.devices` | no flag | `[]` (items `{port, proto, name, address, for}`, `address` a private IPv4 with a port, `proto` as above; `(proto, port)` is unique across `ports.published` and `ports.devices`, the `ports.published` row wins) | `settings.ports_devices` (`core/config/config_file/net_settings.rs`) |
| `ports.sites` | no flag | `[]` (items `{name, ports, for}`: `name` is a host name in lower case ASCII, `ports` are 1 to 16 TCP ports, `for` as above; names are unique; a name is not an IP address, `localhost`, `meshtown` or a name below them) | `settings.ports_sites` (`core/config/config_file/net_settings.rs`) |
| `ports.used_sites` | no flag | `[]` (items `{node, name}`: `name` is a site name as in `ports.sites`, `node` is the full id of the host; names are unique; up to 64 entries; a bad entry drops the whole list) | `settings.ports_used_sites` (`core/config/config_file/net_settings.rs`) |
| `ports.opened` | no flag | `[]` (items `{node, port, proto, local}`, `proto` as above) | `settings.ports_opened` (`core/config/config_file/net_settings.rs`) |
| `web.enabled` | no flag | `true` | `core/web_gui` |
| `web.port` | `--web-port` | 7777 | `core/web_gui` |
| `web.access` | no flag (command `meshtown access page localhost\|localnet`) | `"localnet"` | `core/web_gui/auth/access.rs` (section 8.1) |
| `web.ifaces` | no flag (command `meshtown access ifaces`) | `[]` (automatic) | `process.web_ifaces`; the network interfaces over which the page accepts clients, same values as `socks.ifaces`. A list that would shut out the current connection gives 422 |
| `log.ring_lines` | no flag | 2000 | `core/web_gui` |
| `log.readers` | no flag | not set (nobody) | `settings.log_readers` (`core/config/config_file/net_settings.rs`); `null`, `"all"` or a list of up to 64 full node ids. The members who may read the log of this node over `meshtown/log/1`. A change of the town key clears it; a value from `--set` applies in every town |
| `shadowsocks.enabled` | no flag | `false` | `process.shadowsocks_enabled`; the switch for the Shadowsocks entrance for phones. Takes effect after a restart |
| `shadowsocks.port` | no flag | 8388 | `process.shadowsocks_port`; the port of the Shadowsocks entrance, 1024…65535. Takes effect after a restart |
| `shadowsocks.endpoint` | no flag | `""` (not set) | `process.shadowsocks_endpoint`; the `host:port` that a phone link names: a host name, an IPv4 address or an IPv6 address in brackets, and a port 1…65535. Takes effect after a restart |
| `node.name` | no flag | a name from a pair of pool words (`words.rs`) | node identity |
| `net.transports`, `net.discovery`, `net.sync`, `net.relay` | no flag | `["hyper"]`, `["invite","cache","hyperdht"]`, `"mesh"`, `"network"` | section 8.3 |

`network.key` is the only file field that is not in the page document (section 4). There is no default key. If you
give no flag and the file has no key, the node starts without a town.

### Exit through another VPN

`exit.interface` makes the node send the connections that it opens for other members only through the named
interface, for example another VPN (`"wg0"`, `"utun4"`).

- The binding covers TCP connections to sites, UDP sessions and the exit's own DNS queries.
- It does not cover links between nodes, site checks and the direct local proxy: they use the regular routing table.
- If the interface is missing, down or cannot be bound, the exit refuses the connection (reply code 8). The exit
  does not use the regular internet connection, so no data leaks.
- On Linux kernels before 5.7 the binding needs the `CAP_NET_RAW` capability.

Code: `core/iface_bind/`, `core/exit/outbound/dial.rs`.

### `checks.geo_markers`

- Key: `checks.geo_markers`; type: a list of strings; default: `[]`; file only (no command-line flag, no web editing).
- The list holds extra phrases. A phrase marks a page that says "not available in your region" instead of the real
  content. The domain check adds them to the three built-in English phrases (`not available in your`,
  `unavailable in your country`, `geo-restricted`).
- Matching ignores case (full Unicode lowercasing), so a phrase in any script works: the node lowercases the phrase
  when it reads the file, and it lowercases the page text before the search.
- Limits: up to 32 phrases, each up to 64 characters (characters, not bytes). The node trims phrases and drops empty
  phrases and repeats. If the list is longer, a phrase is longer or an item is not a string, the node rejects the
  whole key. The error names `checks.geo_markers`, and the default (an empty list) stays.
- Example: `"checks": { "geo_markers": ["not offered in your area", "service unavailable here"] }`.
- Why: stub pages differ by site and language, and the built-in list covers only common English wording. This key
  lets a node owner add the wording of the sites that matter to them.

The file does not store these, even though a flag exists:

- `--site` adds the domain to the **node's own list**. The node stores this list in `replica/domains.bin` (not in
  the config) and does not send it to other members.
- `--block-site` is a debug flag (`blocked_domains` in `node/config.rs`), not a setting.
- `--invite` is a one-time join, not state.

Paired flags (`--socks` and `--no-socks`, and so on) exist because of the file: without a positive form, one run
could not turn SOCKS on when the file turns it off. The last flag of a pair wins.

The node still accepts an old `transport.mode` key and ignores it. The log shows `deprecated fields ignored and dropped on the next write: transport.mode`, and the key disappears at the next write.

---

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
    "route":     { "exits": [] },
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
  setting. The page document has no `node.name` field today; adding it changes the page API.
- **`network.key` is only in the file.** The page never receives it. `GET /api/config` does not contain it,
  `PUT /api/config` ignores it, and the page sees `network.label` and `network.masked`. The page gets the whole town
  key only on "Copy" (`GET /api/network/key`). Otherwise the key would be in every `/api/config` reply, in the tab
  history and in debug dumps. Two actions change it, `POST /api/network/join` and `/create`. They write this file,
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
- **`tunnel.enabled` is in the file** (a setting, not a build flag; off by default). It stores the state that the
  person wants. When the value changes, the node turns virtual network mode on or off. At a start with `true`, the
  node turns virtual network mode on. If `available` is `false` (a build without the tunnel helper, or a system that
  has none), the node rejects enabling with the code `not_available`, and only `false` gets into the file.
  A write that names `tunnel.enabled: true` starts the tunnel again, also when the value did not change. Use it after
  a failed start.
- **`tunnel.apps` is in the file** (a list of strings, empty by default): the applications whose traffic goes into
  the mesh in virtual network mode when `tunnel.apps_mode` is `selected`. An entry is an executable name
  (`chrome.exe`) or a full path; names match without regard to case. The field is live. The node stores a change at
  once, but the helper reads the list when it starts, so the change takes effect the next time the person turns
  virtual network mode on. If one request sets both `tunnel.apps` and `tunnel.enabled`, the node starts with the new
  list.
- **`tunnel.apps_mode` is in the file** (`all` by default, or `selected`; live like `tunnel.apps`). With `all`, every
  application goes through virtual network mode, and the file keeps the stored `tunnel.apps` list unused, so
  switching back to `selected` finds it. With `selected`, only the listed applications go through. `selected` with
  an empty list turns nothing on (`tunnel.enabled: true` stays in the file, and virtual network mode stays off). A
  file that the node wrote before the field existed has no key. In such a file, a non-empty `tunnel.apps` means
  `selected`, and an empty one means `all`. The next write adds the key. A wrong value is a field error and means
  `all`. An older build ignores the key and treats any non-empty list as `selected`, so a return to the older build
  loses the mode.
- **`autostart.enabled` is in the file and accepts `true`.** It stores the last choice made on the page. The file
  value alone never creates or removes the login entry; only a save from the page does. The page shows the value
  read from the system.

---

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
`config set <path> <value>` (section 2). Once the file matches the flag, the page shows no "set by a flag at
startup" mark for that field.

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
  file. The page marks them "set by a flag at startup, takes effect after a restart without the flag" and allows
  editing. The town key is in the list like the other fields. A node that starts with `--key` or `MESHTOWN_KEY`
  shows the label and mask of the key that it uses, not the label and mask of the key in the file.
- `file.state` is `ok` | `created` | `unreadable` | `invalid`; `message` is English text from the node.
- `file.writable: false` means the directory is read-only (a router image, a write-protected flash drive). The page
  shows the settings and disables "Save" **before** the person presses it, not after the node refuses the save.
- `field_errors` lists the fields that the node could not read from the file. The page shows them once, in a strip
  above the form, and removes the strip after the first successful save.

---

## 6. Writing

The node writes the file in four cases:

1. a successful `PUT /api/config`;
2. the first start when there is no file, with **defaults** and no flag values;
3. `config set` when no node runs: the one field (section 2);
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

---

## 7. What is not in the settings file

| What | Where it is | Why not here |
|---|---|---|
| page password | the `web-password` file next to it (section 8.2) | the node gives the config to the page through `GET /api/config`, and the node must not give the password hash to the page or put it in a backup |
| page token | the `web-token` file next to it | the page rewrites the whole config and must not receive the token; the "New token" button changes it, not a setting |
| node secret | in the **envelope** of the same file, next to `config` (section 4) | identity, not a setting. The node does not give it to the page or put it in a backup. Otherwise a copy would put one identity on two computers |
| domain list | the node's own document (`replica/`), without reconciliation | the node's personal list, not a config field |
| `blocked_domains` | only the flag `--block-site` | debugging |

**The town key is in the config**, and there is no separate `network-key` file. `--key` or `MESHTOWN_KEY` overrides
the file (`core/config/config_file/overrides.rs`). If there is no flag, no variable and no key in the file, the node
starts without a town and does not create one. On "Home" the page shows the panel "You haven't joined a town yet"
with the buttons "Join with an invite" and "Create a new town".

The settings export has no key, so a copy restores the settings but not the town.

---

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
<state directory>/config.json              the main network and the process settings
<state directory>/nets/<id>/config.json    one extra network
```

`<id>` is six characters from `a-z` and `2-7`. The node skips a folder whose name is not such an id, and it skips a
folder without `config.json`. The node reads `nets/` at startup, only when it uses the main settings file
(`--no-config` reads nothing).

- **Envelope.** The envelope has the same fields as the main file (`rev`, `saved_at`, `identity.secret`,
  `config.version`) and one more field, `created_unix`: the time when the node created the extra town. Extra towns
  start in the order of `(created_unix, id)`. If `created_unix` is missing, the node uses 0. If its value is not a
  number, the node uses 0 and adds a field error.
- **Only town settings.** `config` holds the town rows (for example the town key, node name, transport, exit,
  routes, ports, checks and domains) and nothing else. Every extra town has its own identity secret and its own
  files beside it (peer cache, peer names, replica).
- **The node ignores process keys.** `exit.max_streams`, `exit.stream_window_kib`, `socks.*`, `proxy.*`, `web.*`,
  `log.*`, `node.memory_*`, `node.recv_window_fixed_kib`, `node.recv_budget_mib`, `autostart.*` and `tunnel.*` always come from the main file. If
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
  and cache files). The node never starts a folder named `left-*` and never reuses its name as an id.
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
