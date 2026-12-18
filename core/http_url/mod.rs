//! A small URL front end for the three places that need one: a relay address (`normalize`)
//! and the host of a typed domain (`host`). It covers practical inputs of the `url` crate
//! (http/https, IDN hosts, IPv4/IPv6 literals) and refuses exotic ones.
//!
//! - `error` — `UrlError`: why an address was refused
//! - `ip` — the canonical text of IP literals in a host
//! - `punycode` — the Punycode encoder for one domain label

mod error;
mod host;
mod ip;
mod normalize;
mod punycode;

pub use error::UrlError;
pub use host::host;
pub use normalize::normalize;

#[cfg(test)]
#[path = "diff_tests.rs"]
mod diff_tests;
