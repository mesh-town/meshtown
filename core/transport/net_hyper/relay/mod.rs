//! Relay through a network member: the candidate list, the pick book and the node that serves as a relay.
//!
//! Other modules:
//! - `book` — which relay a dial to a peer uses: last success, else next candidate
//! - `host` — the relay node of this member: start, announcement, close
//! - `opts` — options of the relay node: key, who may pair, how it is announced
//! - `served` — what a running relay offers to the network now
//! - `source` — where relay candidates for a dial come from
//! - `step` — what the relay host does next

pub(crate) mod book;
pub(crate) mod host;
pub(crate) mod opts;
pub(crate) mod served;
mod source;
mod step;
#[cfg(test)]
pub(crate) mod test_stub;

pub(crate) use book::{RelayBook, RelayPick};
pub(crate) use host::{spawn_host, RelayHost};
pub(crate) use opts::relay_opts;
pub use opts::RelayAdmit;
pub use source::{RelayAdvert, RelayCandidate, RelaySource};
