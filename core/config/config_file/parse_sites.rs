//! Pure parser of the `ports.sites` array: the list is either valid as a whole or dropped as a whole, like
//! `ports.published`. A site is a name, 1 to 16 TCP ports and a recipient circle.

use std::collections::HashSet;

use serde_json::Value;

use super::parse_ports::audience_of;
use crate::ports_sharing::sites::record::ports_fit;
use crate::ports_sharing::sites::{site_name, Site};
use crate::ports_sharing::types::MAX_PORT_LIST_ENTRIES;

fn ports_of(v: &Value) -> Option<Vec<u16>> {
    let ports = v
        .get("ports")?
        .as_array()?
        .iter()
        .map(|p| u16::try_from(p.as_u64()?).ok())
        .collect::<Option<Vec<_>>>()?;
    ports_fit(&ports).then_some(ports)
}

fn site_one(v: &Value) -> Option<Site> {
    Some(Site {
        name: site_name(v.get("name")?.as_str()?)?,
        ports: ports_of(v)?,
        audience: audience_of(v)?,
    })
}

pub(super) fn parse_sites_list(a: &[Value]) -> Option<Vec<Site>> {
    let list = a.iter().map(site_one).collect::<Option<Vec<_>>>()?;
    let mut seen = HashSet::new();
    let unique = list.iter().all(|s| seen.insert(s.name.clone()));
    (list.len() <= MAX_PORT_LIST_ENTRIES && unique).then_some(list)
}

#[cfg(test)]
#[path = "parse_sites_tests.rs"]
mod tests;
