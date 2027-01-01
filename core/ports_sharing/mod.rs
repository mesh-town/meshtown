//! Publishing our own TCP ports to network members and opening others': the `meshtown/port/1` protocol,
//! `port/tcp/` entries in the shared document.
//!
//! What it does: the publication vocabulary (types, entry key and value, protocol frame, table
//! of our own publications, reading and writing the document); the other modules build on this vocabulary.
//! What it does not do: it does not decide who is a member and does not copy bytes itself; `mod.rs` has no logic.
//! Links: the right — `crate::members::membership`, the document — `crate::proxy::domains::DomainList`, byte copying
//! — `crate::exit`.
//!
//! Files: `types` — types; `record` — entry key and value; `frame` — protocol frame;
//! `table` — table of our own publications; `target` — where a published port leads; `store` — the document; `server`, `announce`, `open`,
//! `dial` — the publishing and opening sides (imported by full path).
//!
//! Other modules:
//! - `places` — the limits on incoming TCP streams and UDP sessions, shared between members
//! - `request_read` — reads one request frame from a stream within one deadline
//! - `sites` — sites of this node shared with network members by name
//! - `udp` — UDP port publishing: length-prefixed datagram frames over one stream per sender
//! - `withdraw` — cuts an open stream when the owner closes the access

pub mod announce;
pub mod dial;
pub mod frame;
pub mod open;
mod places;
pub mod record;
mod request_read;
pub mod server;
pub mod sites;
pub mod store;
pub mod table;
pub mod target;
pub mod types;
mod udp;
pub(crate) mod withdraw;

#[cfg(test)]
mod device_tests;
#[cfg(test)]
pub(crate) mod test_support;

pub use dial::{dial_peer_port, dial_site, PortDialError, PortReach, PortStream};
pub use frame::{
    encode_port_reply, encode_port_request, encode_site_request, parse_port_reply,
    parse_port_request, parse_site_request, port_code_text, request_tail_len, PortRequest,
    SiteRequest, PORT_ALPN, PORT_CODE_BAD_REQUEST, PORT_CODE_BUSY, PORT_CODE_CONNECT_FAILED,
    PORT_CODE_NOT_PUBLISHED, PORT_CODE_OK, PORT_CODE_REFUSED, PORT_FRAME_VERSION,
    PORT_FRAME_VERSION_PROTO, PORT_FRAME_VERSION_SITE,
};
pub use record::{
    decode_port_record, encode_port_record, port_from_key, port_key, port_prefix, PortRecord,
    PORT_RECORD_VERSION,
};
pub use server::{port_service_counted, port_service_with_sites};
pub use sites::{Site, SiteState, SitesDoc, SitesTable, UsedSite};
pub use store::{PortView, PortsDoc};
pub use table::{LocalState, PublishedPortsTable};
pub use target::ShareTarget;
#[cfg(test)]
pub use test_support::port_service;
pub use types::{
    Audience, Opened, Proto, Published, SharedDevice, MAX_NAME_CHARS, MAX_PORT_LIST_ENTRIES,
};
