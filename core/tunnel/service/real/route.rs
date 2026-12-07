//! The default route after a service that died: `tproxy-config` takes it away while the tunnel runs and only its
//! orderly end gives it back, so a killed service leaves the Mac without one.

use std::net::IpAddr;
use std::process::Command;

use crate::tunnel::service::mac::held_net::{self as net, Net};

/// The default route as `route -n get default` prints it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct DefaultRoute {
    pub(super) interface: String,
    pub(super) gateway: Option<String>,
}

fn value<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key.trim() == name).then(|| value.trim())
    })
}

/// The route out of the output of `route -n get default`; none when the table has no default (`not in table`).
pub(super) fn parse_default(text: &str) -> Option<DefaultRoute> {
    let interface = value(text, "interface")?.to_string();
    let gateway = value(text, "gateway").map(str::to_string);
    Some(DefaultRoute { interface, gateway })
}

/// The default route is added through the router of `primary` when the table has none; a primary interface that
/// is a tunnel device (or none) means there is nothing to go back to.
pub(super) fn ensure_default(
    get: impl FnOnce() -> Option<String>,
    primary: impl FnOnce() -> Option<Net>,
    add: impl FnOnce(IpAddr) -> std::io::Result<()>,
) -> std::io::Result<bool> {
    if get().is_some_and(|text| parse_default(&text).is_some()) {
        return Ok(false);
    }
    let Some(net) = primary().filter(|net| !net.is_tunnel()) else {
        return Ok(false);
    };
    add(net.router).map(|()| true)
}

use super::TUN_GATEWAY;

fn is_tunnel(iface: &str) -> bool {
    iface.starts_with("utun")
}

/// The default route goes back to the tunnel when the tunnel is up (its gateway lies on a `utun`) and the default is
/// missing or on a physical interface, as a DHCP lease after a network change leaves it. A default on another
/// `utun` is another tunnel's and is left. A default bound to an interface (`UGScIg`) makes `change` refuse with
/// "Address already in use", so the bound one is deleted first (a refusal is only logged). After the move the
/// interface-scoped default of the primary network is added again (the kernel drops it with the address; sockets
/// bound to the interface need it; a refusal is only logged) and the table is read once more: a default still on a
/// physical interface is an error. `change` runs `route -n <args>`; a missing default is added directly, a refused
/// `change` falls back to `delete default` and `add default`.
pub(super) fn reclaim_default(
    mut get: impl FnMut() -> Option<String>,
    gateway_iface: impl FnOnce() -> Option<String>,
    primary: impl FnOnce() -> Option<Net>,
    mut change: impl FnMut(&[&str]) -> std::io::Result<()>,
) -> std::io::Result<bool> {
    let current = get().and_then(|text| parse_default(&text));
    if current
        .as_ref()
        .is_some_and(|route| is_tunnel(&route.interface))
    {
        return Ok(false);
    }
    if !gateway_iface().is_some_and(|iface| is_tunnel(&iface)) {
        return Ok(false);
    }
    let moved = match &current {
        None => change(&["add", "default", TUN_GATEWAY]),
        Some(route) => move_default(&route.interface, &mut change),
    };
    restore_scoped_default(primary, &mut change);
    moved?;
    verify_in_tunnel(get().and_then(|text| parse_default(&text)))?;
    Ok(true)
}

fn move_default(
    iface: &str,
    change: &mut impl FnMut(&[&str]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if let Err(e) = change(&["delete", "-ifscope", iface, "default"]) {
        tracing::debug!("bound default route not deleted: {e}");
    }
    if change(&["change", "default", TUN_GATEWAY]).is_err() {
        let _ = change(&["delete", "default"]);
        change(&["add", "default", TUN_GATEWAY])?;
    }
    Ok(())
}

fn verify_in_tunnel(route: Option<DefaultRoute>) -> std::io::Result<()> {
    let Some(route) = route else {
        return Err(std::io::Error::other(
            "the default route is missing after the move",
        ));
    };
    if is_tunnel(&route.interface) {
        return Ok(());
    }
    Err(std::io::Error::other(format!(
        "the default route stayed on {}",
        route.interface
    )))
}

/// `add -ifscope <iface> default <router>` for the primary network; nothing when it is missing or a tunnel.
fn restore_scoped_default(
    primary: impl FnOnce() -> Option<Net>,
    change: &mut impl FnMut(&[&str]) -> std::io::Result<()>,
) {
    let Some(net) = primary().filter(|net| !net.is_tunnel()) else {
        return;
    };
    let router = net.router.to_string();
    if let Err(e) = change(&["add", "-ifscope", &net.iface, "default", &router]) {
        tracing::debug!("scoped default route not added: {e}");
    }
}

fn route(args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("/sbin/route").args(args).output()
}

fn get_default() -> Option<String> {
    let out = route(&["-n", "get", "default"]).ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn add_default(router: IpAddr) -> std::io::Result<()> {
    run_route(&["add", "default", &router.to_string()])
}

fn run_route(args: &[&str]) -> std::io::Result<()> {
    let mut full = vec!["-n"];
    full.extend_from_slice(args);
    let out = route(&full)?;
    route_result(out.status.success(), &String::from_utf8_lossy(&out.stderr))
}

/// `route(8)` may report a refusal in text only (`writing to routing socket: Address already in use`) and exit 0.
pub(super) fn route_result(success: bool, stderr: &str) -> std::io::Result<()> {
    if success && !stderr.contains("writing to routing socket") {
        return Ok(());
    }
    Err(std::io::Error::other(stderr.trim().to_string()))
}

/// The network changed under a running tunnel: the default route goes back into it. Blocks.
pub(crate) fn reclaim_default_route() -> bool {
    let gateway_iface = || {
        let out = route(&["-n", "get", TUN_GATEWAY]).ok()?;
        parse_default(&String::from_utf8_lossy(&out.stdout)).map(|route| route.interface)
    };
    reclaim_default(get_default, gateway_iface, net::primary, run_route).unwrap_or_else(|e| {
        tracing::warn!("cannot put the default route back into the tunnel: {e}");
        false
    })
}

/// At the start of the service: a missing default route is put back. Blocks.
pub(crate) fn restore_default_route() {
    match ensure_default(get_default, net::primary, add_default) {
        Ok(true) => crate::node::output::say("route", "the default route was missing; put back"),
        Ok(false) => {}
        Err(e) => tracing::warn!("cannot put the default route back: {e}"),
    }
}

#[cfg(test)]
#[path = "route_tests.rs"]
mod tests;
