//! Pure parser of the `ports.used_sites` array: the list is either valid as a whole or dropped as a whole, like
//! `ports.sites`. An entry is a site name and the node whose site the guest agreed to use.

use std::collections::HashSet;

use serde_json::Value;

use crate::ports_sharing::sites::{site_name, UsedSite};
use crate::ports_sharing::types::MAX_PORT_LIST_ENTRIES;
use crate::transport::net::PeerId;

fn used_one(v: &Value) -> Option<UsedSite> {
    Some(UsedSite {
        name: site_name(v.get("name")?.as_str()?)?,
        node: v.get("node")?.as_str()?.parse::<PeerId>().ok()?,
    })
}

/// A name that is not allowed, a bad node id or a repeated name drops the whole list: one name has one node.
pub(super) fn parse_used_sites_list(a: &[Value]) -> Option<Vec<UsedSite>> {
    let list = a.iter().map(used_one).collect::<Option<Vec<_>>>()?;
    let mut seen = HashSet::new();
    let unique = list.iter().all(|s| seen.insert(s.name.clone()));
    (list.len() <= MAX_PORT_LIST_ENTRIES && unique).then_some(list)
}

#[cfg(test)]
#[path = "parse_used_sites_tests.rs"]
mod tests;
