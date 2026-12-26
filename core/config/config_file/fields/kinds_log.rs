//! The "log readers" value kind: who may read the log of this device over the network.

use serde_json::Value;

use crate::ports_sharing::types::Audience;

use super::super::parse_ports::audience_value;
use super::kinds_list::audience_json;
use super::value::Kind;

/// `log.readers`: `null` — nobody (`None`), `"all"` or a list of ids. A bad value leaves the log closed.
pub(crate) struct LogReaders;

impl Kind<Option<Audience>> for LogReaders {
    fn parse(&self, v: &Value) -> Option<Option<Audience>> {
        if v.is_null() {
            return Some(None);
        }
        audience_value(v).map(Some)
    }
    fn expected(&self) -> String {
        "null (nobody), \"all\" or a list of up to 64 node ids".to_string()
    }
    fn default_text(&self, _: &Option<Audience>) -> String {
        "null".to_string()
    }
    fn to_json(&self, v: &Option<Audience>) -> Option<Value> {
        v.as_ref().map(audience_json)
    }
}

#[cfg(test)]
#[path = "kinds_log_tests.rs"]
mod tests;
