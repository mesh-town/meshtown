//! The made-up network interfaces of the demo: the page shows these, never the interfaces of the host.

use std::net::Ipv4Addr;

use meshtown_core::web_gui;

/// (name, address, mask, has broadcast) of the made-up interfaces.
pub(crate) fn demo_ifaces() -> Vec<(String, Ipv4Addr, Ipv4Addr, bool)> {
    let mask = Ipv4Addr::new(255, 255, 255, 0);
    vec![
        (
            "eth0".to_string(),
            Ipv4Addr::new(192, 168, 1, 14),
            mask,
            true,
        ),
        (
            "wlan0".to_string(),
            Ipv4Addr::new(10, 20, 30, 5),
            mask,
            true,
        ),
    ]
}

/// Puts the made-up interfaces in place of the ones of the OS; the first one is the default route.
pub(crate) fn install_demo_ifaces() {
    let ifaces = demo_ifaces();
    let default_ip = ifaces.first().map(|i| i.1);
    web_gui::set_demo_ifaces(ifaces, default_ip);
}

#[cfg(test)]
#[path = "ifaces_tests.rs"]
mod tests;
