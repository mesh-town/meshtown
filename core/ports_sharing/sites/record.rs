//! Key and value of a site entry in the shared document: `site/<name>/` and postcard `SiteRecord`.
//! Pure functions without a network.

use serde::{Deserialize, Serialize};

use crate::ports_sharing::types::{Audience, MAX_PORT_LIST_ENTRIES};

use super::types::{site_name, Site, MAX_SITE_PORTS};

/// Version of the entry value layout.
pub const SITE_RECORD_VERSION: u8 = 1;

/// The start of every site key.
pub const SITE_PREFIX: &str = "site/";

/// Entry key `site/<name>/`. The slash at the end is required: `del` removes all keys with the prefix,
/// and `site/a` without a slash would remove `a.b` too.
pub fn site_key(name: &str) -> Vec<u8> {
    format!("{SITE_PREFIX}{name}/").into_bytes()
}

/// The name from a key. Strict: the name must be in its stored form, so `site/a/b/` and `site/A/` give `None`.
pub fn site_from_key(key: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(key).ok()?;
    let name = text.strip_prefix(SITE_PREFIX)?.strip_suffix('/')?;
    site_name(name).filter(|stored| stored == name)
}

/// Entry value in the document. postcard layout: `v` — 1 byte; `ports` — a varint of the count and a varint
/// per port; `audience` — a varint of the variant number (`0` = `All`, `1` = `Nodes` and a list of keys).
/// A new field goes only at the end while `v = 1`; an incompatible layout needs a new `v`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteRecord {
    pub v: u8,
    pub ports: Vec<u16>,
    pub audience: Audience,
}

impl From<&Site> for SiteRecord {
    fn from(s: &Site) -> Self {
        SiteRecord {
            v: SITE_RECORD_VERSION,
            ports: s.ports.clone(),
            audience: s.audience.clone(),
        }
    }
}

/// Bytes of the entry value.
pub fn encode_site_record(r: &SiteRecord) -> Vec<u8> {
    postcard::to_stdvec(r).expect("SiteRecord has no serialization errors")
}

/// Parses the value; `None` on any error, an unknown version and exceeding the limits.
pub fn decode_site_record(bytes: &[u8]) -> Option<SiteRecord> {
    let r: SiteRecord = postcard::from_bytes(bytes).ok()?;
    (r.v == SITE_RECORD_VERSION && ports_fit(&r.ports) && audience_fits(&r.audience)).then_some(r)
}

/// One to 16 ports, none is 0, none repeats. The length is checked first: a long list from another
/// node must not cost a comparison of every pair.
pub(crate) fn ports_fit(ports: &[u16]) -> bool {
    (1..=MAX_SITE_PORTS).contains(&ports.len())
        && ports.iter().all(|p| *p != 0)
        && all_differ(ports)
}

fn all_differ(ports: &[u16]) -> bool {
    ports
        .iter()
        .enumerate()
        .all(|(i, p)| !ports[..i].contains(p))
}

fn audience_fits(a: &Audience) -> bool {
    match a {
        Audience::All => true,
        Audience::Nodes(ids) => ids.len() <= MAX_PORT_LIST_ENTRIES,
    }
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
