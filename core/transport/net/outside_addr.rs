//! The address of this node as other nodes see it: behind a NAT, the outside address of the router.
//! The `hyper` transport writes it; the exit reads it, to treat it as an own address.
//! The module does not ask for the address and does not write the log.

// Without the `hyper` transport and the exit, nobody uses the address.
#![cfg_attr(not(feature = "net-hyper"), allow(dead_code))]

use std::net::Ipv4Addr;
use std::sync::{Mutex, PoisonError};

/// The last known outside address.
pub(crate) struct OutsideAddr(Mutex<Option<Ipv4Addr>>);

impl OutsideAddr {
    pub(crate) const fn new() -> OutsideAddr {
        OutsideAddr(Mutex::new(None))
    }

    /// Takes the new address. `None` means "not known now" and keeps the last one.
    pub(crate) fn note(&self, addr: Option<Ipv4Addr>) {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *last = addr.or(*last);
    }

    pub(crate) fn current(&self) -> Option<Ipv4Addr> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The address of this process.
pub(crate) fn process() -> &'static OutsideAddr {
    static PROCESS: OutsideAddr = OutsideAddr::new();
    &PROCESS
}

#[cfg(test)]
#[path = "outside_addr_tests.rs"]
mod tests;
