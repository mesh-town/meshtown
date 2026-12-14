//! The `ports.used_sites` value kind: names the guest agreed to open through a chosen host.

use serde_json::Value;

use crate::ports_sharing::sites::UsedSite;

use super::super::parse_used_sites::parse_used_sites_list;
use super::value::Kind;

const EXPECTED_USED_SITES: &str =
    "a list of {name, node} without repeated names, up to 64, name is a host name in lower case ASCII, node is the id of the host";

/// `ports.used_sites`: the list is either accepted whole or dropped whole.
pub(crate) struct UsedSitesList;

impl Kind<Vec<UsedSite>> for UsedSitesList {
    fn to_json(&self, v: &Vec<UsedSite>) -> Option<Value> {
        Some(v.iter().map(used_json).collect())
    }
    fn parse(&self, v: &Value) -> Option<Vec<UsedSite>> {
        parse_used_sites_list(v.as_array()?)
    }
    fn expected(&self) -> String {
        EXPECTED_USED_SITES.to_string()
    }
    fn default_text(&self, _: &Vec<UsedSite>) -> String {
        "[]".to_string()
    }
}

/// An entry in the file: `node`, `name`.
#[derive(serde::Serialize)]
struct UsedOut {
    node: String,
    name: String,
}

fn used_json(s: &UsedSite) -> Value {
    let out = UsedOut {
        node: s.node.to_string(),
        name: s.name.clone(),
    };
    serde_json::to_value(out).unwrap_or(Value::Null)
}
