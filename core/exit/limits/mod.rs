//! Limits of the exit side: a cap on live exit streams and a memory-based guard.
//!
//! What it does: counts live streams per process (`ExitLimits`), refuses new ones when the cap or
//! the memory ceiling is reached. Members share the places only when four fifths of one of them
//! are taken.
//! What it doesn't do: it doesn't touch open streams and doesn't read the machine memory size.
//!
//! Files: `gate` — the counter, the slot guard and the busy reasons; `rss` — the cached process
//! memory check and the ceiling formula; `share` — held places per member and the share each may take;
//! `window` — the cap on unacknowledged bytes per stream.
//!
//! Other modules:
//! - `line_rate` — rate limit for repeated log lines, with a count of held-back lines

mod gate;
mod line_rate;
mod rss;
mod share;
mod window;

pub(crate) use gate::Busy;
pub use gate::ExitLimits;
pub(crate) use gate::LoadView;
#[cfg(test)]
pub(crate) use gate::StreamSlot;
pub(crate) use line_rate::{KeyedLineRate, LineRate};
pub(crate) use rss::rss_ceiling_kib;
