# Changes to tun2proxy 0.8.6

Upstream: https://github.com/tun2proxy/tun2proxy (MIT, see `LICENSE`). Copied from the crates.io release 0.8.6.

- Removed: `src/bin/`, tests, scripts, platform packaging files; the library is built as a plain `lib`.
- Added `src/router.rs`: `SessionRouter` (decides, by the session's source address, which SOCKS credentials its
  handshake carries), `Proto`, and a keyed cache used inside the crate.
- `run_with_router` and `general_run_async_with_router` take a router; `run` and `general_run_async` are unchanged
  and delegate with a router that never overrides anything.
- The TCP/UDP session handlers pick the proxy manager by the router's credentials; the UDP gateway keeps one client
  (and one connection pool) per distinct credentials, so differently routed sessions never share a gateway stream.
- `virtual_dns::shared`: the table of virtual DNS addresses is one per process and pool, not one per run, so a second
  run of the tunnel keeps the addresses the first one handed out; `VirtualDns::new` starts at a random address inside
  the pool, and the wrap-around skips the network address. Marked `// mesh town:` in the code.
- `TUN_IPV4` (the address of the adapter the copy creates) is re-exported from `tproxy_config`. Marked `// mesh town:`.
- `virtual_dns_of` picks the table for a run (`lib.rs`); `MAPPING_TIMEOUT` is 300 s, not 60. Marked `// mesh town:`.
