//! The names a guest uses: per network the list of `{name, host}` and the last refusal of each row.
//!
//! What it does: keeps the lists of every saved network, also of a network that is stopped, and decides which
//! host a requested name belongs to. A name in two networks gives `Conflict`.
//! What it does not do: it does not dial and does not know the state of a network (`NetDirectory` does).
//! A list is replaced whole; a row that did not change keeps its last refusal, a new row has none.

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use crate::config::config_file::NetSlotId;
use crate::ports_sharing::sites::{site_name, UsedSite};
use crate::ports_sharing::PortReach;
use crate::proxy::socks5::Target;
use crate::transport::net::PeerId;

/// A used name with the reason of the last refusal; a success clears it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UsedRow {
    pub site: UsedSite,
    pub last_error: Option<PortReach>,
}

/// Which way a requested name goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum UsedHit {
    /// The name is used in one network: the host owns it.
    Host {
        net: NetSlotId,
        name: String,
        host: PeerId,
    },
    /// The name is used in more than one network: no host is asked.
    Conflict { name: String },
}

/// The lists of all networks; clones share the lists.
#[derive(Clone, Default)]
pub(crate) struct UsedSites(Arc<RwLock<Lists>>);

/// The lists and the networks that left: a later `set` of a left network does nothing.
#[derive(Default)]
struct Lists {
    rows: BTreeMap<NetSlotId, Vec<UsedRow>>,
    left: std::collections::BTreeSet<NetSlotId>,
}

impl UsedSites {
    /// Replaces the list of `net`; an empty list removes it. Rows that did not change keep their refusal.
    pub(crate) fn set(&self, net: &NetSlotId, list: &[UsedSite]) {
        let mut lists = self.0.write().unwrap_or_else(|e| e.into_inner());
        let lists = &mut *lists;
        if lists.left.contains(net) {
            return;
        }
        let all = &mut lists.rows;
        if list.is_empty() {
            all.remove(net);
            return;
        }
        let old = all.get(net).cloned().unwrap_or_default();
        let kept = |site: &UsedSite| {
            let same = old.iter().find(|row| row.site == *site);
            same.and_then(|row| row.last_error)
        };
        let rows = list
            .iter()
            .map(|site| UsedRow {
                site: site.clone(),
                last_error: kept(site),
            })
            .collect();
        all.insert(net.clone(), rows);
    }

    /// The network left the process: its list goes away at once and no later `set` brings it back.
    pub(crate) fn leave(&self, net: &NetSlotId) {
        let mut lists = self.0.write().unwrap_or_else(|e| e.into_inner());
        lists.rows.remove(net);
        lists.left.insert(net.clone());
    }

    /// Where the target goes, or `None` when no network uses the name. An address never matches. An empty
    /// directory answers before the name is parsed: the datagram path asks for every datagram.
    pub(crate) fn hit(&self, target: &Target) -> Option<UsedHit> {
        let Target::Domain(raw) = target else {
            return None;
        };
        let all = &self.0.read().unwrap_or_else(|e| e.into_inner()).rows;
        if all.is_empty() {
            return None;
        }
        let name = site_name(&without_empty_labels(raw))?;
        let found: Vec<(NetSlotId, PeerId)> = all
            .iter()
            .flat_map(|(net, rows)| rows.iter().map(move |row| (net, row)))
            .filter(|(_, row)| row.site.name == name)
            .map(|(net, row)| (net.clone(), row.site.node))
            .collect();
        match found.as_slice() {
            [] => None,
            [(net, host)] => Some(UsedHit::Host {
                net: net.clone(),
                name,
                host: *host,
            }),
            _ => Some(UsedHit::Conflict { name }),
        }
    }

    /// Every used name of every network, ascending, without repeats.
    pub(crate) fn names(&self) -> Vec<String> {
        let all = &self.0.read().unwrap_or_else(|e| e.into_inner()).rows;
        let names: std::collections::BTreeSet<String> = all
            .values()
            .flat_map(|rows| rows.iter().map(|row| row.site.name.clone()))
            .collect();
        names.into_iter().collect()
    }

    /// The rows of one network with their last refusal.
    pub(crate) fn rows(&self, net: &NetSlotId) -> Vec<UsedRow> {
        let all = &self.0.read().unwrap_or_else(|e| e.into_inner()).rows;
        all.get(net).cloned().unwrap_or_default()
    }

    /// Records the last refusal (`None` — a success) of the row `name` + `host` of `net`. A row that is gone
    /// or has another host is not touched.
    pub(crate) fn note(&self, net: &NetSlotId, name: &str, host: PeerId, error: Option<PortReach>) {
        let mut lists = self.0.write().unwrap_or_else(|e| e.into_inner());
        let rows = lists.rows.get_mut(net).into_iter().flatten();
        for row in rows.filter(|r| r.site.name == name && r.site.node == host) {
            row.last_error = error;
        }
    }
}

/// The name as DNS reads it: an empty label is skipped, so `stand..` and `.stand` ask for `stand`.
fn without_empty_labels(raw: &str) -> String {
    let labels: Vec<&str> = raw.split('.').filter(|label| !label.is_empty()).collect();
    labels.join(".")
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
