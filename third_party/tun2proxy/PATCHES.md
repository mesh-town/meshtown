# Changes to tun2proxy 0.8.6

Upstream: https://github.com/tun2proxy/tun2proxy (MIT, see `LICENSE`). Copied from the crates.io release 0.8.6.

## Library layout

- Removed: `src/bin/`, tests, scripts, platform packaging files; the library is built as a plain `lib`.

## Session routing

- Added `src/router.rs`: `SessionRouter` (decides, by the session's source address, which SOCKS credentials its
  handshake carries), `Proto`, and a keyed cache used inside the crate.
- `run_with_router` and `general_run_async_with_router` take a router; `run` and `general_run_async` are unchanged
  and delegate with a router that never overrides anything.
- The TCP/UDP session handlers pick the proxy manager by the router's credentials; the UDP gateway keeps one client
  (and one connection pool) per distinct credentials, so differently routed sessions never share a gateway stream.

## Virtual DNS and adapter addresses

- `virtual_dns::shared`: the table of virtual DNS addresses is one per process and pool, not one per run, so a second
  run of the tunnel keeps the addresses the first one handed out; `VirtualDns::new` starts at a random address inside
  the pool, and the wrap-around skips the network address. Marked `// mesh town:` in the code.
- `src/tun_addr.rs`: `TUN_IPV4`, `TUN_NETMASK` and `TUN_GATEWAY` of the adapter the copy creates, re-exported from the crate
  (`TUN_IPV4` used to come from `tproxy_config`). On Linux they are `192.0.2.33`, `255.255.255.252` and `192.0.2.34`
  (TEST-NET-1, `/30`), so the adapter never overlaps a home network; other systems keep `10.0.0.33/24` and `10.0.0.1`.
  `tun_addr::tproxy_args()` (also exported) builds the `TproxyArgs` with those values, and `general_run_async_with_router`
  starts from it, so the device, the route and the DNS server match. Marked `// mesh town:`.
- `virtual_dns_of` picks the table for a run (`lib.rs`); `MAPPING_TIMEOUT` is 300 s, not 60. Marked `// mesh town:`.

## TCP and UDP transport

- `ipstack` is taken from an upstream revision (`github.com/narrowlink/ipstack`, `1aa64c27e276`, version `1.0.2-dev`) instead
  of the 1.0.1 release: it carries half-close handling for TCP (data in a segment with FIN, reply after the client shuts
  down its write side, timeouts in `CloseWait`/`LastAck`). Go back to the crates.io release once one `>= 1.0.2` is out.
- `src/udpgw_hub.rs`: one UDP gateway connection (one `conn_id`) per application source socket and credentials, instead
  of one per source/destination pair. The hub task owns the connection; each flow of the socket forwards its datagrams
  to it, and a reply is handed to the flow whose destination it came from. A reply from an address the socket never
  wrote to is dropped. Flows to port 53 and flows whose destination is a virtual-DNS address (the frame carries a
  domain) keep the old per-pair connection. Connection opening is `open_gateway_stream` in `lib.rs`. Tests:
  `src/udpgw_hub_tests.rs` (dev-dependency `etherparse`).

## Windows adapter library

- `src/wintun_file.rs`: `wintun.dll` is loaded by its full path, next to the program, not by its short name, which
  Windows searches for in several folders (`general_api.rs`). Marked `// mesh town:`. Tests: `src/wintun_file_tests.rs`.
