//! Own synchronization on top of `crate::transport::net`: topic membership by flooding (`flood`)
//! and own record replica (`replica`).
//! References only the network core; there is no node layer or external network libraries here.
//!
//! - `framing` — the common stream frame: u32 length and postcard

pub mod flood;
mod framing;
pub mod replica;
