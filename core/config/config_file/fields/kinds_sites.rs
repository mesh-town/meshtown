//! The `ports.sites` value kind: names the owner opens to the network members.

use serde_json::Value;

use crate::ports_sharing::sites::Site;

use super::super::parse_sites::parse_sites_list;
use super::kinds_list::audience_json;
use super::value::Kind;

const EXPECTED_SITES: &str =
    "a list of sites {name, ports, for} without repeated names, up to 64, name is a host name in lower case ASCII, ports are 1 to 16 numbers without repeats, for is \"all\" or a list of ids";

/// `ports.sites`: the list is either accepted whole or dropped whole.
pub(crate) struct SitesList;

impl Kind<Vec<Site>> for SitesList {
    fn to_json(&self, v: &Vec<Site>) -> Option<Value> {
        Some(v.iter().map(site_json).collect())
    }
    fn parse(&self, v: &Value) -> Option<Vec<Site>> {
        parse_sites_list(v.as_array()?)
    }
    fn expected(&self) -> String {
        EXPECTED_SITES.to_string()
    }
    fn default_text(&self, _: &Vec<Site>) -> String {
        "[]".to_string()
    }
}

/// A site in the file: `name`, `ports`, `for`.
#[derive(serde::Serialize)]
struct SiteOut {
    name: String,
    ports: Vec<u16>,
    #[serde(rename = "for")]
    audience: Value,
}

fn site_json(s: &Site) -> Value {
    let out = SiteOut {
        name: s.name.clone(),
        ports: s.ports.clone(),
        audience: audience_json(&s.audience),
    };
    serde_json::to_value(out).unwrap_or(Value::Null)
}
