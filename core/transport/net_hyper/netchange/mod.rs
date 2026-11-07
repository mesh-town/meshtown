//! OS network change for the `hyper` transport: the event source and the reaction. Declarations only.

mod dht;
mod manual;
mod react;
mod source;

pub(crate) use dht::{spawn, DhtReact};
#[cfg(test)]
pub(crate) use manual::WithManual;
#[cfg(test)]
pub(crate) use react::{react_loop, NetReact};
pub(crate) use source::NetEvent;
