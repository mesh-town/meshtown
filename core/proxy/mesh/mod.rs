//! Mesh host addresses for the proxy.
//!
//! Other modules:
//! - `catalog` — device list and address lookup
//! - `connected` — page of the bare `meshtown` name: devices that opened ports to this node
//! - `host` — parsing of `.meshtown` hosts and address links
//! - `open` — opens a mesh address for a proxy connection: member port stream or answer page
//! - `open_page` — collects fields and serves pages for mesh hosts that cannot be opened
//! - `page` — HTML answer pages
//! - `page_connected` — the "browser is connected" page of the bare `meshtown` name
//! - `page_html` — HTML building blocks and per-variant bodies of the answer pages
//! - `page_serve` — serves an answer page on an in-memory stream
//! - `page_texts` — answer page texts with `{key}` substitution marks
//! - `page_tls` — self-signed TLS for the answer page
//! - `probe` — browser probe marks that prove a browser reached the node through its proxy

pub(crate) mod catalog;
pub(super) mod connected;
pub(crate) mod host;
pub(crate) mod open;
pub(super) mod open_page;
pub(super) mod page;
pub(super) mod page_connected;
pub(super) mod page_html;
pub(super) mod page_serve;
pub(super) mod page_texts;
pub(super) mod page_tls;
pub(crate) mod probe;
#[cfg(test)]
pub(crate) mod tls_test_client;
