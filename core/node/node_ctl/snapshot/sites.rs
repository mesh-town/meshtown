//! The `ports.network_sites` section of the snapshot: the site names other nodes share with this node, and the
//! names this node uses. The first part is pure assembly from the document; the second part is a read-time overlay
//! of the used names, which live in the directory of the process proxy.

use std::collections::{HashMap, HashSet};

use crate::ports_sharing::sites::SiteView;
use crate::proxy::sites::registry::UsedRow;
use crate::transport::net::PeerId;
use crate::web_gui::NetSite;

/// Who is on the network now: the names of the members and the set of members.
struct Who<'a> {
    names: &'a HashMap<PeerId, String>,
    online: &'a HashSet<PeerId>,
}

impl Who<'_> {
    fn site(&self, node: PeerId, name: &str, ports: Vec<u16>, shared: bool) -> NetSite {
        NetSite {
            node: node.to_string(),
            node_name: self.names.get(&node).cloned(),
            online: self.online.contains(&node),
            name: name.to_string(),
            ports,
            shared,
            used: false,
            last_error: None,
        }
    }
}

/// The ports of a record that is open to `own_id`; `None` for an unreadable record or one for other nodes.
fn open_ports(v: &SiteView, own_id: PeerId) -> Option<&[u16]> {
    let record = v.record.as_ref()?;
    record
        .audience
        .includes(&own_id)
        .then_some(record.ports.as_slice())
}

/// Builds the rows of the shared names: records of other members that are open to this node. An own record does
/// not go in, and a record of a node that left the network does not either.
pub(super) fn build_network_sites(
    views: &[SiteView],
    own_id: PeerId,
    names: &HashMap<PeerId, String>,
    online: &HashSet<PeerId>,
) -> Vec<NetSite> {
    let who = Who { names, online };
    let theirs = views
        .iter()
        .filter(|v| v.author != own_id && online.contains(&v.author));
    theirs
        .filter_map(|v| Some((v, open_ports(v, own_id)?)))
        .map(|(v, ports)| who.site(v.author, &v.name, ports.to_vec(), true))
        .collect()
}

/// Marks the used names in `rows` and adds the used names that have no record open to this node.
pub(in crate::node::node_ctl) fn overlay_network_sites(
    rows: &mut Vec<NetSite>,
    used: &[UsedRow],
    names: &HashMap<PeerId, String>,
    online: &HashSet<PeerId>,
) {
    let who = Who { names, online };
    for u in used {
        let host = u.site.node.to_string();
        let found = rows
            .iter_mut()
            .find(|r| r.name == u.site.name && r.node == host);
        match found {
            Some(row) => mark_used(row, u),
            None => rows.push(unshared_row(&who, u)),
        }
    }
}

fn mark_used(row: &mut NetSite, u: &UsedRow) {
    row.used = true;
    row.last_error = u.last_error;
}

fn unshared_row(who: &Who<'_>, u: &UsedRow) -> NetSite {
    let mut row = who.site(u.site.node, &u.site.name, Vec::new(), false);
    mark_used(&mut row, u);
    row
}

#[cfg(test)]
#[path = "sites_tests.rs"]
mod tests;
