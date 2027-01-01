//! Exit protocol `meshtown/exit/1`: a node opens a connection to a domain on behalf of a network member.
//!
//! What it does: accepts a request frame (version, domain name, port), checks permission and conditions,
//! opens a connection to the domain and shuttles bytes between the QUIC stream and the TCP socket;
//! on the other side it asks a member for the same and keeps one connection per member.
//! What it does not do: it does not parse what is inside the tunnel, does not limit speed, and does not
//! build chains longer than one hop. It does not limit ports or domains: the exit owner serves any domain on any
//! port, except addresses of local and service networks and its own (`address_guard`,
//! code 7). The exit owner controls only `exit.enabled`.
//! Links: permission comes from `crate::members::membership`, the list from `crate::proxy::domains`, the address from `crate::site_checks::doh`;
//! this protocol is called by `crate::proxy`.
//!
//! Files: `outbound` — where and how the exit connects outward (the address guard: its tables are pure functions, the probe
//! of the node's own address uses a socket without packets; address choice, refusals, dialing: IPv4 first, then IPv6 from AAAA records), `clients` — the registry of exit clients (who is currently going through
//! the node), `frame` — the request/reply frame, codes and their parsing (pure functions, no networking);
//! `server` — the handler of incoming connections (`ExitConfig`, `exit_service`, `serve_exit_stream`);
//! `pool` — connections to members and the `ask_exit_to_connect` request (`pool_dial` — the dial of one
//! connection); `splice` — shuttling bytes between
//! the network stream and TCP, shared by both sides; `report` — `[exit]` and `[exit-client]` lines every 5 s while traffic flows;
//! `gateway_memo` — exits that refused the UDP gateway target (asked again after a while);
//! `udpgw` — UDP datagrams over one exit stream (the conventional target 240.0.0.1:7300);
//! `traffic` — exit traffic speed per peer (a registry of samples for `/api/state`).
//!
//! Other modules:
//! - `ask_reply` — reads the exit's reply to a request: version byte, then code byte
//! - `cut` — cuts an exit connection when the member list stops admitting the peer
//! - `internal_net` — list of internal sites and private ranges an exit user may reach
//! - `limits` — cap on live exit streams and a memory-based guard
//! - `load` — counts admission decisions and derives the "overloaded" state
//! - `pool_busy` — pace of "busy" log lines and per-exit refusal counts in the pool
//! - `request_read` — reads the request frame of an incoming exit stream
//! - `splice_progress` — byte progress of one splice direction, used to tell idle from busy
//! - `stream_tasks` — tasks of one connection's exit streams; they end with the connection
//! - `traffic_store` — per-day exit traffic on disk; 7-day totals survive a restart
//! - `windowed_copy` — copy with a cap on bytes written but not yet flushed

mod ask_reply;
mod clients;
mod cut;
mod frame;
mod gateway_memo;
pub(crate) mod internal_net;
mod limits;
pub(crate) mod load;
mod outbound;
mod pool;
mod pool_busy;
mod pool_dial;
mod report;
mod request_read;
mod server;
mod splice;
mod splice_progress;
mod stream_tasks;
#[cfg(test)]
pub(crate) mod test_support;
pub mod traffic;
pub mod traffic_store;
mod udpgw;
mod windowed_copy;

pub use ask_reply::ExitBusy;
pub use clients::{Clients, EXIT_CLIENT_LINGER};
pub use frame::{
    encode_exit_request, exit_code_text, parse_exit_request, EXIT_ALPN,
    EXIT_CODE_ADDRESS_FORBIDDEN, EXIT_CODE_BAD_REQUEST, EXIT_CODE_CONNECT_FAILED,
    EXIT_CODE_INTERFACE_DOWN, EXIT_CODE_NOT_IN_LIST, EXIT_CODE_NO_ADDRESS, EXIT_CODE_OK,
    EXIT_CODE_PORT_NOT_ALLOWED, EXIT_CODE_REFUSED, EXIT_PROTOCOL_VERSION,
};
pub use gateway_memo::{GatewayMemo, GATEWAY_REFUSAL_TTL};
pub(crate) use internal_net::system_lookup;
pub use internal_net::InternalNet;
pub(crate) use limits::rss_ceiling_kib;
#[cfg(test)]
pub(crate) use limits::Busy;
pub use limits::ExitLimits;
pub(crate) use limits::KeyedLineRate;
pub(crate) use limits::LoadView;
pub(crate) use limits::StreamSlot;
pub(crate) use load::Answer;
#[cfg(test)]
pub(crate) use outbound::site_address_unless_own;
pub(crate) use outbound::{
    connect_in_order, is_forbidden, is_own_address, is_private_v4, is_shareable, is_site_address,
    on_this_computer,
};
pub use udpgw::{is_gateway_target, UDPGW_HOST, UDPGW_PORT};
// Consumed by the node-side UDP bridge.
pub use pool::{ask_exit_to_connect, PeerConnPool, StreamBusy, CONNECT_WAIT, OPEN_STREAM_TIMEOUT};
pub use server::{exit_service, ExitConfig};
pub use splice::{splice, HALF_CLOSE_GRACE};
pub use traffic::{Direction, ExitTraffic, PeerRate, PeerTotals};
pub(crate) use udpgw::attach as attach_gateway;
pub(crate) use udpgw::codec as udpgw_codec;
pub(crate) use udpgw::serve as serve_gateway;
