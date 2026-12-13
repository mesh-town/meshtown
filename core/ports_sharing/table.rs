//! Table of our own publications: the list, the local check status of each port and a "the list changed"
//! signal for the announcer. The methods are synchronous; the lock is not carried across `.await`.

use std::sync::{Arc, Mutex};

use tokio::sync::{watch, Notify};

use super::record::PortRecord;
use super::target::ShareTarget;
use super::types::{Audience, Proto, Published, SharedDevice};

/// Result of the last port check on this device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalState {
    /// Not checked.
    Unknown,
    /// Responds.
    Ok,
    /// Does not respond.
    Refused,
}

/// The right to a port and the place it leads to, read together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    pub audience: Audience,
    pub target: ShareTarget,
}

/// One row: the entry shown to members, where it leads and the result of the last check.
type Row = (Published, ShareTarget, LocalState);
type Rows = Vec<Row>;

/// Both lists as set by the owner; `rows` is derived from them.
struct Lists {
    published: Vec<Published>,
    devices: Vec<SharedDevice>,
    rows: Rows,
}

/// Rows of both lists without repeats of (protocol, port): the first one wins, `published` goes first;
/// all statuses are `Unknown`.
fn fresh_rows(published: &[Published], devices: &[SharedDevice]) -> Rows {
    let own = published
        .iter()
        .map(|p| (p.clone(), ShareTarget::Local(p.port)));
    let shared = devices
        .iter()
        .map(|d| (Published::from(d), ShareTarget::Device(d.address)));
    let mut rows: Rows = Vec::new();
    for (p, target) in own.chain(shared) {
        if rows
            .iter()
            .all(|(q, _, _)| (q.proto, q.port) != (p.proto, p.port))
        {
            rows.push((p, target, LocalState::Unknown));
        }
    }
    rows
}

/// The status carries over only if the old row has the same protocol, port and target and the entry is
/// entirely equal.
fn kept_state(old: &Rows, p: &Published, target: ShareTarget) -> LocalState {
    match old
        .iter()
        .find(|(q, _, _)| (q.proto, q.port) == (p.proto, p.port))
    {
        Some((q, t, s)) if *t == target && PortRecord::from(q) == PortRecord::from(p) => *s,
        _ => LocalState::Unknown,
    }
}

/// Shared state of the table behind an `Arc`.
#[derive(Clone)]
pub struct PublishedPortsTable {
    lists: Arc<Mutex<Lists>>,
    changed: Arc<Notify>,
    /// Counts list replacements; every stream in service waits on it (see `withdraw`).
    version: Arc<watch::Sender<u64>>,
}

impl PublishedPortsTable {
    /// A table from a publication list, all statuses are `Unknown`; does not wake `changed`.
    pub fn new(published: Vec<Published>) -> PublishedPortsTable {
        PublishedPortsTable::with_devices(published, vec![])
    }

    /// A table from both lists, all statuses are `Unknown`; does not wake `changed`.
    pub fn with_devices(
        published: Vec<Published>,
        devices: Vec<SharedDevice>,
    ) -> PublishedPortsTable {
        let rows = fresh_rows(&published, &devices);
        PublishedPortsTable {
            lists: Arc::new(Mutex::new(Lists {
                published,
                devices,
                rows,
            })),
            changed: Arc::new(Notify::new()),
            version: Arc::new(watch::channel(0).0),
        }
    }

    /// Replaces the list of ports and always wakes `changed` (the permit accumulates, a change is not lost).
    pub fn set_published(&self, published: Vec<Published>) {
        self.replace(|lists| lists.published = published);
    }

    /// Replaces the list of devices, as `set_published` does for ports.
    pub fn set_devices(&self, devices: Vec<SharedDevice>) {
        self.replace(|lists| lists.devices = devices);
    }

    fn replace(&self, change: impl FnOnce(&mut Lists)) {
        let mut guard = self.lists.lock().unwrap();
        change(&mut guard);
        let mut rows = fresh_rows(&guard.published, &guard.devices);
        for (p, target, state) in rows.iter_mut() {
            *state = kept_state(&guard.rows, p, *target);
        }
        guard.rows = rows;
        drop(guard);
        self.version.send_modify(|v| *v += 1);
        self.changed.notify_one();
    }

    /// The recipient circle of a port; `None` if the port is not published.
    pub fn audience_of(&self, proto: Proto, port: u16) -> Option<Audience> {
        self.share_of(proto, port).map(|s| s.audience)
    }

    /// The recipient circle and the target of a port in one read; `None` if the port is not published.
    pub fn share_of(&self, proto: Proto, port: u16) -> Option<Share> {
        let lists = self.lists.lock().unwrap();
        lists
            .rows
            .iter()
            .find(|(p, _, _)| (p.proto, p.port) == (proto, port))
            .map(|(p, target, _)| Share {
                audience: p.audience.clone(),
                target: *target,
            })
    }

    /// Records the result of a port check; if there is no such port (removed in a race), nothing, `changed` is not woken.
    pub fn set_local_state(&self, proto: Proto, port: u16, state: LocalState) {
        let mut lists = self.lists.lock().unwrap();
        if let Some(row) = lists
            .rows
            .iter_mut()
            .find(|(p, _, _)| (p.proto, p.port) == (proto, port))
        {
            row.2 = state;
        }
    }

    /// Rows of both lists, ports first, in the order of the last `new`/`set_published`/`set_devices`.
    pub fn published_with_state(&self) -> Vec<(Published, LocalState)> {
        let lists = self.lists.lock().unwrap();
        lists
            .rows
            .iter()
            .map(|(p, _, state)| (p.clone(), *state))
            .collect()
    }

    /// The target of a row; `None` if the port is not published.
    pub fn target_of(&self, proto: Proto, port: u16) -> Option<ShareTarget> {
        self.share_of(proto, port).map(|s| s.target)
    }

    /// The address behind a device row, as text; `None` for a port of this node.
    pub fn device_address(&self, proto: Proto, port: u16) -> Option<String> {
        match self.target_of(proto, port)? {
            ShareTarget::Device(a) => Some(a.to_string()),
            ShareTarget::Local(_) => None,
        }
    }

    /// A receiver that sees every replacement after this call. Subscribe BEFORE reading the share.
    pub(crate) fn subscribe(&self) -> watch::Receiver<u64> {
        self.version.subscribe()
    }

    /// The list change signal; there is a single waiter — the announcer.
    pub fn changed_signal(&self) -> Arc<Notify> {
        self.changed.clone()
    }
}

#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "table_devices_tests.rs"]
mod devices_tests;
