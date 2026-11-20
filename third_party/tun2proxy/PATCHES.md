# Changes to tun2proxy 0.8.6

Upstream: https://github.com/tun2proxy/tun2proxy (MIT, see `LICENSE`). Copied from the crates.io release 0.8.6.

- Removed: `src/bin/`, tests, scripts, platform packaging files; the library is built as a plain `lib`.
- Added `src/router.rs`: `SessionRouter` (decides, by the session's source address, which SOCKS credentials its
  handshake carries), `Proto`, and a keyed cache used inside the crate.
- `run_with_router` and `general_run_async_with_router` take a router; `run` and `general_run_async` are unchanged
  and delegate with a router that never overrides anything.
- The TCP/UDP session handlers pick the proxy manager by the router's credentials; the UDP gateway keeps one client
  (and one connection pool) per distinct credentials, so differently routed sessions never share a gateway stream.
