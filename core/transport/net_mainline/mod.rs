//! The network member record (roster format) and its clock re-export. The directory holds no mainline DHT code.
//!
//! Other modules:
//! - `record` — format and encryption of the DHT record, the member list

pub mod record;

pub use crate::clock::unix_secs as unix_now;
pub use record::{entry_from_addr, entry_to_addr, seal, Roster, RosterEntry, ENTRY_TTL_SECS};
