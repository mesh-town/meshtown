//! Network facade: `NetStack` and the `NetStackBuilder` builder (there is no logic here).
//! `services` — handlers and acceptor, `builder` — building, `stack` — operation and closing.

mod builder;
mod services;
mod stack;
#[cfg(test)]
pub(crate) mod test_support;

pub use builder::NetStackBuilder;
pub use services::ServiceHandler;
#[cfg(test)]
pub use stack::NetSnapshot;
pub use stack::{NetStack, WeakStack};
