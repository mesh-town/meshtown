//! The network member record (roster format) and its clock re-export. The directory holds no mainline DHT code.

pub mod record;

pub use crate::clock::unix_secs as unix_now;
pub use record::{entry_from_addr, entry_to_addr, seal, Roster, RosterEntry, ENTRY_TTL_SECS};
