//! OS network change for the `hyper` transport: the event source and the reaction. Declarations only.
//!
//! Other modules:
//! - `change` — what changed in the network, as a reason for the log
//! - `dht` — real executor of the reaction: a townjump DHT node and the dial state
//! - `phone_route` — the route of a phone when the system names none
//! - `react` — reaction to a network change: close sessions, `suspend`, `resume`
//! - `source` — network change events: network fingerprint and a `netwatch` wrapper

mod change;
mod dht;
mod phone_route;
mod react;
mod source;

pub(crate) use dht::{spawn, DhtReact};
