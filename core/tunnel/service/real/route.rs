//! The default route after a service that died: `tproxy-config` takes it away while the tunnel runs and only its
//! orderly end gives it back, so a killed service leaves the Mac without one.

use std::net::IpAddr;
use std::process::Command;

use crate::tunnel::service::mac::held::net::{self, Net};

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

fn route(args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("/sbin/route").args(args).output()
}

fn get_default() -> Option<String> {
    let out = route(&["-n", "get", "default"]).ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn add_default(router: IpAddr) -> std::io::Result<()> {
    let out = route(&["-n", "add", "default", &router.to_string()])?;
    if out.status.success() {
        return Ok(());
    }
    Err(std::io::Error::other(
        String::from_utf8_lossy(&out.stderr).trim().to_string(),
    ))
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
