//! Network facade: `NetStack` and the `NetStackBuilder` builder (there is no logic here).
//! `services` — handlers and acceptor, `builder` — building,
//! `service_gate` — who may use which service, `stack` — operation and closing.

mod builder;
mod service_gate;
mod services;
mod stack;
#[cfg(test)]
pub(crate) mod test_support;

pub use builder::NetStackBuilder;
pub use service_gate::{CloseWith, ServiceGate};
pub use services::ServiceHandler;
#[cfg(test)]
pub use stack::NetSnapshot;
pub use stack::{NetStack, WeakStack};
