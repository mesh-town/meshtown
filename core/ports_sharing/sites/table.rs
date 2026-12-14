//! Table of our own sites: the list, the check state of each row and two signals — "the list changed" for the
//! announcer and a counter of replacements for the code that serves connections. The methods are synchronous;
//! the lock is not carried across `.await`.

use std::sync::{Arc, Mutex};

use tokio::sync::{watch, Notify};

use crate::ports_sharing::types::Audience;

use super::types::{Site, SiteState};

type Rows = Vec<(Site, SiteState)>;

/// The state carries over only if the old row has the same name and first port: a check of another target
/// never marks a new one.
fn kept_state(old: &Rows, site: &Site) -> SiteState {
    let same = |s: &Site| s.name == site.name && s.ports.first() == site.ports.first();
    match old.iter().find(|(s, _)| same(s)) {
        Some((_, state)) => *state,
        None => SiteState::Unknown,
    }
}

fn audience_in(rows: &Rows, name: &str, port: u16) -> Option<Audience> {
    let (site, _) = rows
        .iter()
        .find(|(s, _)| s.name == name && s.ports.contains(&port))?;
    Some(site.audience.clone())
}

/// Shared state of the table behind an `Arc`.
#[derive(Clone)]
pub struct SitesTable {
    rows: Arc<Mutex<Rows>>,
    changed: Arc<Notify>,
    /// Counts list replacements; it grows after the list is replaced.
    version: Arc<watch::Sender<u64>>,
}

impl SitesTable {
    /// A table from a list, all states are `Unknown`; does not wake `changed`.
    pub fn new(sites: Vec<Site>) -> SitesTable {
        let rows = sites.into_iter().map(|s| (s, SiteState::Unknown)).collect();
        SitesTable {
            rows: Arc::new(Mutex::new(rows)),
            changed: Arc::new(Notify::new()),
            version: Arc::new(watch::channel(0).0),
        }
    }

    /// Replaces the list and always wakes `changed` (the permit accumulates, a change is not lost).
    /// A row keeps its state only when its name and first port stay the same.
    pub fn set_sites(&self, sites: Vec<Site>) {
        let mut guard = self.rows.lock().unwrap();
        let rows = sites
            .into_iter()
            .map(|s| {
                let state = kept_state(&guard, &s);
                (s, state)
            })
            .collect();
        *guard = rows;
        drop(guard);
        self.version.send_modify(|v| *v += 1);
        self.changed.notify_one();
    }

    /// The rows in list order.
    pub fn sites_with_state(&self) -> Vec<(Site, SiteState)> {
        self.rows.lock().unwrap().clone()
    }

    /// The name and first port of the first row whose state is unknown.
    pub(crate) fn first_unknown(&self) -> Option<(String, u16)> {
        let rows = self.rows.lock().unwrap();
        rows.iter()
            .filter(|(_, state)| *state == SiteState::Unknown)
            .find_map(|(site, _)| Some((site.name.clone(), *site.ports.first()?)))
    }

    /// The recipient circle of a name and port; `None` if the site or the port is not in the list.
    pub fn audience_of(&self, name: &str, port: u16) -> Option<Audience> {
        audience_in(&self.rows.lock().unwrap(), name, port)
    }

    /// The recipient circle and a receiver of replacements, taken under one lock: no replacement slips
    /// between the two.
    pub(crate) fn watch_audience(
        &self,
        name: &str,
        port: u16,
    ) -> (watch::Receiver<u64>, Option<Audience>) {
        let rows = self.rows.lock().unwrap();
        (self.version.subscribe(), audience_in(&rows, name, port))
    }

    /// Records the result of a check. Nothing changes if the row is gone or its first port changed, so a
    /// late result never marks a new target. `changed` is not woken.
    pub fn set_state(&self, name: &str, first_port: u16, state: SiteState) {
        let mut rows = self.rows.lock().unwrap();
        let row = rows
            .iter_mut()
            .find(|(s, _)| s.name == name && s.ports.first() == Some(&first_port));
        if let Some(row) = row {
            row.1 = state;
        }
    }

    /// A receiver of the replacement counter.
    pub fn subscribe(&self) -> watch::Receiver<u64> {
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
