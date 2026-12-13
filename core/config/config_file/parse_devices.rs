//! Pure parser of the `ports.devices` array: the list is either valid as a whole or dropped as a whole, like
//! `ports.published`. A device is a port entry plus `address`, a private IPv4 with a port.

use std::collections::HashSet;
use std::net::SocketAddrV4;

use serde_json::Value;

use super::parse_ports::{audience_of, name_of, port_of, proto_of};
use crate::exit::is_private_v4;
use crate::ports_sharing::types::{SharedDevice, MAX_PORT_LIST_ENTRIES};

/// `"192.168.1.50:80"`: a private IPv4 and a port that is not 0. A name, IPv6 or a public address is refused.
fn address_of(v: &Value) -> Option<SocketAddrV4> {
    let addr: SocketAddrV4 = v.get("address")?.as_str()?.parse().ok()?;
    (addr.port() != 0 && is_private_v4(*addr.ip())).then_some(addr)
}

fn device_one(v: &Value) -> Option<SharedDevice> {
    Some(SharedDevice {
        port: port_of(v, "port")?,
        proto: proto_of(v)?,
        name: name_of(v)?,
        audience: audience_of(v)?,
        address: address_of(v)?,
    })
}

pub(super) fn parse_devices_list(a: &[Value]) -> Option<Vec<SharedDevice>> {
    let list = a.iter().map(device_one).collect::<Option<Vec<_>>>()?;
    let mut seen = HashSet::new();
    let unique = list.iter().all(|d| seen.insert((d.proto, d.port)));
    (list.len() <= MAX_PORT_LIST_ENTRIES && unique).then_some(list)
}

#[cfg(test)]
#[path = "parse_devices_tests.rs"]
mod tests;
