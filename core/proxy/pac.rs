//! The proxy auto-config file (PAC): pure functions — recognize the request, build the script and the reply.
//! I/O and the listener port are in `http.rs`; the script text is in `pac.js` next to it.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::ports_sharing::sites::site_name;

/// The PAC path on the proxy port.
pub(super) const PAC_PATH: &str = "/proxy.pac";
/// The script with the `__ROUTE__` and `__MESH__` markers in place of the route strings, and the check for
/// the names the guest uses between two marker lines.
const PAC_TEMPLATE: &str = include_str!("pac.js");
const USED_BEGIN: &str = "  //__USED_BEGIN__\n";
const USED_END: &str = "  //__USED_END__\n";

#[derive(Debug, PartialEq, Eq)]
pub(super) struct PacRequest {
    /// `HEAD`: headers without a body.
    pub head_only: bool,
}

/// `Some` for `GET`/`HEAD` on `/proxy.pac` or `/proxy.pac?…`, otherwise `None`.
pub(super) fn pac_request(method: &str, path: &str) -> Option<PacRequest> {
    let head_only = match method {
        "GET" => false,
        "HEAD" => true,
        _ => return None,
    };
    let rest = path.strip_prefix(PAC_PATH)?;
    if !rest.is_empty() && !rest.starts_with('?') {
        return None;
    }
    Some(PacRequest { head_only })
}

/// The route string for mesh names: a node (SOCKS5, then HTTP proxy), never a `DIRECT` tail.
pub(super) fn pac_proxy_list(proxy: SocketAddr) -> String {
    format!("SOCKS5 {proxy}; PROXY {proxy}")
}

/// The route string for ordinary hosts: the node, plus a `DIRECT` tail unless `strict`.
pub(super) fn pac_route_list(proxy: SocketAddr, strict: bool) -> String {
    let list = pac_proxy_list(proxy);
    if strict {
        return list;
    }
    format!("{list}; DIRECT")
}

/// Strict mode: ordinary hosts have no `DIRECT` fallback when the node does not answer.
static PAC_STRICT: AtomicBool = AtomicBool::new(false);

/// Sets strict mode for every PAC served from now on.
pub fn set_pac_strict(on: bool) {
    PAC_STRICT.store(on, Ordering::Relaxed);
}

/// Whether the PAC currently omits the `DIRECT` fallback.
pub fn pac_strict() -> bool {
    PAC_STRICT.load(Ordering::Relaxed)
}

/// The PAC script: `route` for ordinary hosts, `mesh` for mesh names (`meshtown`, `*.meshtown`) and for the
/// names the guest uses (`used`). With no name to list, the script has no check for them.
pub(super) fn pac_script(route: &str, mesh: &str, used: &[String]) -> String {
    place_used(PAC_TEMPLATE, &used_list(used))
        .replace("__MESH__", mesh)
        .replace("__ROUTE__", route)
}

/// The names in the form the script searches: one space between names. A name that `site_name` would change
/// or refuse, or that has a character a script string cannot hold as it is, stays out.
fn used_list(used: &[String]) -> String {
    let fit = |name: &&String| {
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c);
        site_name(name).as_deref() == Some(name.as_str()) && name.chars().all(plain)
    };
    let names: Vec<&str> = used.iter().filter(fit).map(String::as_str).collect();
    names.join(" ")
}

/// The template with the check for used names filled in with `list`, or without the check when `list` is empty.
/// The marker lines never stay.
fn place_used(template: &str, list: &str) -> String {
    let Some((head, rest)) = template.split_once(USED_BEGIN) else {
        return template.to_string();
    };
    let Some((block, tail)) = rest.split_once(USED_END) else {
        return template.to_string();
    };
    if list.is_empty() {
        return format!("{head}{tail}");
    }
    let block = block.replace("__USED__", &format!(" {list} "));
    format!("{head}{block}{tail}")
}

/// The whole reply; `HEAD` has no body, `Content-Length` is the same.
pub(super) fn pac_reply(script: &str, head_only: bool) -> Vec<u8> {
    let mut out = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/x-ns-proxy-autoconfig\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        script.len()
    )
    .into_bytes();
    if !head_only {
        out.extend_from_slice(script.as_bytes());
    }
    out
}

/// The PAC address on the proxy port.
pub fn pac_url(proxy: SocketAddr) -> String {
    format!("http://{proxy}{PAC_PATH}")
}

#[cfg(test)]
#[path = "pac_tests.rs"]
mod tests;
