//! The `ports.devices` value kind: devices on the local network shared like ports.

use serde_json::Value;

use crate::ports_sharing::types::{Proto, SharedDevice};

use super::super::parse_devices::parse_devices_list;
use super::kinds_list::audience_json;
use super::value::Kind;

const EXPECTED_DEVICES: &str =
    "a list of devices {port, proto, name, address, for} without repeated (proto, port), up to 64, address is a private IPv4 with a port, for is \"all\" or a list of ids";

/// `ports.devices`: the list is either accepted whole or dropped whole.
pub(crate) struct DevicesList;

impl Kind<Vec<SharedDevice>> for DevicesList {
    fn to_json(&self, v: &Vec<SharedDevice>) -> Option<Value> {
        Some(v.iter().map(device_json).collect())
    }
    fn parse(&self, v: &Value) -> Option<Vec<SharedDevice>> {
        parse_devices_list(v.as_array()?)
    }
    fn expected(&self) -> String {
        EXPECTED_DEVICES.to_string()
    }
    fn default_text(&self, _: &Vec<SharedDevice>) -> String {
        "[]".to_string()
    }
}

/// A device in the file: `port`, `proto` (UDP only), `name`, `address`, `for`.
#[derive(serde::Serialize)]
struct DeviceOut {
    port: u16,
    #[serde(skip_serializing_if = "Proto::is_tcp")]
    proto: Proto,
    name: String,
    address: String,
    #[serde(rename = "for")]
    audience: Value,
}

fn device_json(d: &SharedDevice) -> Value {
    let out = DeviceOut {
        port: d.port,
        proto: d.proto,
        name: d.name.clone(),
        address: d.address.to_string(),
        audience: audience_json(&d.audience),
    };
    serde_json::to_value(out).unwrap_or(Value::Null)
}
