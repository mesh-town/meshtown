//! The network member record (roster format) and the clock. The directory holds no mainline DHT code.

pub mod record;

mod clock;

pub use clock::unix_now;
pub use record::{entry_from_addr, entry_to_addr, seal, Roster, RosterEntry, ENTRY_TTL_SECS};
