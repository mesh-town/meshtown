# Node HTTP API contract: how the API gets into the binary

This is part 3 of 4. It continues section "3. How it gets into the binary". `WEB-API.md` is part 1 (1.1–1.5, 1.10, 1.11).
`WEB-API-config.md` is part 2 (1.6–1.8, section 2). `WEB-API-members.md` is part 4 (1.12).

---

## 3. How it gets into the binary

The 10 embedded files are in `core/web_gui/ui/`, next to the server in `core/web_gui/`:

- `index.html`: only the `#app` root and links to the styles and the script;
- 8 stylesheets `css/NN-*.css`;
- one built page script `bundle/app.js` (the Vue shell). The sources are in `core/web_gui/ui/vue/src/`. `make web-build` builds the script.

Each file needs three things: one `include_str!` in the node source (for example, `include_str!("../../web_gui/ui/index.html")`
in `core/web_gui/routes/pages.rs`), one HTTP route, and one entry in the shared "path → content type" table.
The table is `PAGES` in the same file:

| `include_str!` | Route | Content type (table 1.2) |
|---|---|---|
| `include_str!("../../web_gui/ui/index.html")` | `GET /` | `text/html; charset=utf-8` |
| `include_str!("../../web_gui/ui/css/NN-*.css")` (11 files) | `GET /css/NN-*.css` | `text/css; charset=utf-8` |
| `include_str!("../../web_gui/ui/bundle/app.js")` | `GET /bundle/app.js` | `text/javascript; charset=utf-8` |

At build time `core/build.rs` compresses these files with gzip. The binary holds only the compressed bodies.
If the `Accept-Encoding` of the request allows gzip, the node answers a page with `Content-Encoding: gzip`. Otherwise (also
when the header is absent), the node sends the unpacked body. Both answers have `Vary: Accept-Encoding`.

The node does not serve a directory listing of `core/web_gui/ui/`. The handler has exactly 13 paths from `PAGES`. For
any other path (also for the directory itself), the answer is 404 `not_found`.

Embedded file sizes: `bundle/app.js` ~424 KB, `css/*.css` ~54 KB, `index.html` under 1 KB. In total about 480 KB
(about 162 KB gzipped, which is how a browser receives them). The static limit is 450,000 bytes. The total is now above
the limit, so the page-source check `static-limits.test.mjs` gives a warning.

### 3.1 Where the listener sits in the entry point

The process entry is `cli::entry::start` (`core/cli/entry.rs`), an async function under `#[tokio::main]`. The
`meshtown` binary (`core/cli/main.rs`) only calls it. A platform binary (`platforms/<os>/cli/`) passes its tray
backend (`core/tray/`, `platforms/<os>/gui/lib.rs`) to the same entry. So, with a tray, the page listener also runs
on that runtime. The listener is a runtime task and does not occupy the main thread.

**What it runs on.** The listener uses axum 0.8 on hyper, with tower and tower-http, and not a self-made listener without
a web framework. The accept loop is manual, on `hyper::server::conn::http1::Builder`, because `axum::serve` has no hooks
for the header size limit. The module is `core/web_gui/mod.rs` and `core/web_gui/`, next to `core/site_checks/http_min.rs`
(that module is a client; this module is the only HTTP server in the source code).

The server must provide:

- A single limit on the head size: one shared `max_buf_size` = 24 KiB for the request line and headers together.
  If the head is larger, hyper answers with 431 and an empty body, and the node closes the connection.
- A body of up to 256 KiB (the config document is never larger).
- The node does not support `chunked` on input and rejects it with 400.
- Keep-alive. The page polls the state every 2 s and the log every 1 s, and a new connection for every
  poll costs too much.
- `Connection: close`, if the client asks for it.

**Dependencies.**

- `axum` (`default-features=false`, `features=["tokio","http1","json","query"]`) with its own `axum-core`,
  `matchit`, `mime`, `serde_path_to_error`, `serde_urlencoded`.
- Directly also `hyper`, `hyper-util`, `tower`, `tower-http` and `http-body-util`, with the minimal feature sets
  listed in `core/Cargo.toml`.
- `serde_json` serializes the documents.
- `tokio` (`net`, `io-util`), `ring` (the source of randomness for the token), `data-encoding` (the token
  encoding) and `serde` with `derive` are shared with the rest of the node.

**Port.** The node owns the port. The value is `web.port` (default 7777, read-only, section 2 in
`WEB-API-config.md`). The command-line flag has priority over the file.

- The listener binds depending on the access mode `web.access` (section 1.1 in `WEB-API.md`). `localhost` binds
  `127.0.0.1`. `localnet` (default) binds `127.0.0.1` and the private addresses of the networks that `web.ifaces` lets in,
  never public addresses, with a filter by the client IP address. Every 5 seconds, it binds new addresses and closes
  the addresses that are gone. The listener does not support IPv6.
- If the port is busy, the node **does not crash**. It writes a line to the log and keeps running without the page.
- The node keeps the port that the listener started on in the shared process state. The tray and the startup output
  read it from there, not from the config.
- With `web.enabled: false` the node does not start the listener at all.

**Token.** The node generates the token: 32 bytes from `ring::rand::SystemRandom`. The node encodes the token as
Crockford base32 with `data-encoding` and compares it in constant time.

- The token is not in the config file. The node **writes it to disk** as a separate file `web-token` next to the
  config, with permissions 0600 (`CONFIG-FILE.md`).
- The token is not "memory only" for this reason: when the node runs as a service, its stdout goes to the log. If the
  node printed the sign-in URL with the token at startup, the log would contain a secret.
- The file stays after a restart, so open tabs keep working.
- The node generates the token on first start and on rotation. The write is atomic (a temporary file next to it and a
  rename), so a reader never sees half a line.

Who gets the token:

- The tray and scripts read the `web-token` file. They keep the permanent token and need no password.
- A person without the tray signs in with a link that has a **temporary** token, or with a password.
- The node **never prints the permanent token** to stdout or to the log.
- The temporary token has the same form (52 characters). It works once and stays valid for 10 minutes. The node keeps it
  in memory only. The node accepts it only at the exchange endpoint `POST /api/auth/token` (`WEB-API.md`, 1.10), not in
  a header.
- While no password is set, the node prints the temporary token at startup in the line "Mesh Town page: <addresses> —
  sign-in link…". When a password is set, the node prints the URL without a token. `meshtown password reset` issues a
  new temporary token.
- A node without a town key prints the same single URL.

The tray does not need `POST /api/token/rotate` (section 1.8 in `WEB-API-config.md`). The page does not rely on the
tray for it. The route exists for a person who uses the page. Rotation rewrites both the `web-token` file
and the shared process state. So the tray's "Open" item builds the link when the user clicks it, and does not use a
string that the tray saved when it created the menu.

**Shutdown.** The server does not occupy the main thread. `WebHandle::shutdown(deadline)` (`core/web_gui/listener.rs`)
sends a stop signal (a `watch` channel) and waits for the listener task. On the signal the listener stops
accepting new connections, lets started requests finish within its drain time, and closes. The process host
(`core/node/host/run.rs`) calls it after all towns stop. The deadline is the
drain time, so loopback connections do not delay the exit.

The server has no special "I am shutting down" response and does not need one. The server drops the connections. The
page handles this: the poll catches the connection error and shows "Mesh Town is not responding" (section 1.3 in
`WEB-API.md`).

### 3.2 What the web listener takes from the config module

The config module (`core/config/config_file/mod.rs`) has a fixed public interface. The interface
covers most of sections 1.6–1.7 (`WEB-API-config.md`). The mapping is literal:

| contract field | where it comes from |
|---|---|
| the `config` document (always about the file, section 1.6, `WEB-API-config.md`) | `RunConfig.file_settings` |
| effective values (for `GET /api/state`, for example `socks.listen`) | `RunConfig.effective_settings` |
| `rev` in `GET`/`PUT /api/config` | `FileReport.rev` |
| `node.identity` (section 1.3, `WEB-API.md`) | `FileReport.persistent_identity` |
| `node.identity_reason: "declined"` | `FileReport.identity_declined` — set **only** by the `--no-config` flag |
| `node.identity_reason: "file_preserved"` | `FileReport.overwrite_refused` — the file parsed, but overwriting would lose the user's data and the node could not make a backup. The node leaves the original on purpose |
| `node.identity_reason: "file_problem"` | the identity was not saved, and neither `identity_declined` nor `overwrite_refused` is set |
| 409 `stale_rev` with the updated document | `save_config_file(path, Some(rev), …)` → `SaveError::StaleRev(rev from disk)` |
| 500 `config_write_failed`, text in `file.message` | `SaveError::Io(text)` |

Each reason has a separate `FileReport` field, and no reason has finer parts. The check order is `identity_declined`,
then `overwrite_refused`, then everything else. The order matters, because with `--no-config` the node does not touch
the file at all, and the second field has no meaning in that case. To explain the problem in words, the node uses
`file.message` and `file.field_errors`, not the reason code (section 1.3, `WEB-API.md`).

If `FileReport` gets a fourth flag, extend the contract **by agreement**. The page branches on these values and does
not accept a new value without a warning.

The config module does not do two things, so the listener does them.

**`file.writable`.** The listener checks the directory itself on every request (section 1.6 in
`WEB-API-config.md`).

**The document in a 409 response.** `SaveError::StaleRev` has only a number, the revision from disk, and not the
content. The response must return the fresh document in full (section 1.7 in `WEB-API-config.md`). So the listener
reads the document with a separate call, `config_file::load_config_file(path)`, and expects `LoadedConfigFile::Parsed`.

- The code must handle this case and not treat it as impossible. Between the revision refusal and this read, something
  may have damaged or deleted the file, and `load_config_file` then returns something other than `Parsed`.
- Then there is nothing to put in the 409, so the answer is a 500 `config_write_failed` with the cause in
  `file.message`.
- The page shows a file problem and not a revision conflict. The user's edits stay in the form.
