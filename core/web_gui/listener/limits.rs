//! The places of the page: how many connections it serves at once.
//!
//! What it does: a connection takes a place before the node reads it and gives it back when the place is dropped.
//! Connections from this computer have their own share. Connections from the networks share another one, with a
//! limit per address.
//! What it doesn't do: it does not close a connection and does not wait for a free place.
//! Links: taken in `accept`.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Connections from this computer at once.
pub(super) const LOOPBACK_PLACES: usize = 64;
/// Connections from all other addresses at once.
pub(super) const NETWORK_PLACES: usize = 64;
/// Connections from one address outside this computer at once.
pub(super) const PLACES_PER_ADDRESS: usize = 16;

/// The taken places.
#[derive(Default)]
struct Counts {
    loopback: usize,
    network: usize,
    /// The places of each network address; an address with no place has no entry.
    by_address: HashMap<IpAddr, usize>,
}

impl Counts {
    /// Takes a place for `client`. A refusal changes nothing.
    fn take(&mut self, client: IpAddr) -> bool {
        if client.is_loopback() {
            return self.take_loopback();
        }
        self.take_network(client)
    }

    fn take_loopback(&mut self) -> bool {
        let free = self.loopback < LOOPBACK_PLACES;
        self.loopback += usize::from(free);
        free
    }

    fn take_network(&mut self, client: IpAddr) -> bool {
        let held = self.by_address.get(&client).copied().unwrap_or(0);
        if self.network >= NETWORK_PLACES || held >= PLACES_PER_ADDRESS {
            return false;
        }
        self.network += 1;
        self.by_address.insert(client, held + 1);
        true
    }

    fn give_back(&mut self, client: IpAddr) {
        if client.is_loopback() {
            self.loopback -= 1;
            return;
        }
        self.give_back_network(client);
    }

    fn give_back_network(&mut self, client: IpAddr) {
        self.network -= 1;
        let held = self.by_address.remove(&client).unwrap_or(0);
        if held > 1 {
            self.by_address.insert(client, held - 1);
        }
    }
}

/// The places of one page; clones share them.
#[derive(Clone, Default)]
pub(super) struct Places(Arc<Mutex<Counts>>);

/// A taken place; dropping it gives the place back, also when the task is cancelled.
pub(super) struct Place {
    places: Places,
    client: IpAddr,
}

impl Places {
    /// A place for a connection from `client`; `None` — the limit is reached.
    pub(super) fn take(&self, client: IpAddr) -> Option<Place> {
        let taken = self.counts().take(client);
        taken.then(|| Place {
            places: self.clone(),
            client,
        })
    }

    fn counts(&self) -> MutexGuard<'_, Counts> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.places.counts().give_back(self.client);
    }
}

#[cfg(test)]
#[path = "limits_tests.rs"]
mod tests;
