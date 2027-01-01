//! The address the tray gives to the browser or to the desktop window. The address of a page carries the
//! permanent token. Neither of them must get it: a browser keeps it in history and in the process list, and a
//! window can keep the page for a long time. The tray asks the node for a one-time link and puts that token in
//! the address. The program on the page port must first prove that it knows the permanent token. Without that
//! proof there is no address. A proven node that gives no link leaves an address without a token.

use std::time::Duration;

use crate::web_gui::probe::{call_within, token_is_well_formed};

const BROWSER_TIMEOUT: Duration = Duration::from_secs(2);
const WINDOW_TIMEOUT: Duration = Duration::from_secs(1);

/// The address for the browser. It never holds the permanent token. `None`: the program on the page port did
/// not prove that it is the node. Each step of the call waits at most two seconds.
pub(crate) fn for_browser(url: &str) -> Option<String> {
    ask_for(url, BROWSER_TIMEOUT, "{}")
}

/// The address for the desktop window, with the same rule as `for_browser`. Its one-time token signs in like
/// the permanent one. Each step of the call waits at most one second.
pub(crate) fn for_window(url: &str) -> Option<String> {
    ask_for(url, WINDOW_TIMEOUT, r#"{"window":true}"#)
}

/// Whether the program on the port of `url` proves that it knows the token of `url`.
pub(super) fn is_own_node(url: &str) -> bool {
    let Some((port, token)) = proof_parts(url) else {
        return false;
    };
    call_within(
        WINDOW_TIMEOUT,
        port,
        &token,
        "GET",
        "/api/auth/status",
        None,
    )
    .is_ok()
}

/// The port and the token of `url`. `None` when the call could not ask for a proof: `call_within` asks for one
/// only with a well-formed token.
fn proof_parts(url: &str) -> Option<(u16, String)> {
    let token = param_of(url, "token").filter(|t| token_is_well_formed(t))?;
    Some((port_of(url)?, token))
}

/// Asks the node for a link of the kind that `body` names. The node must prove on the same connection that it
/// knows the token, before the token goes out.
fn ask_for(url: &str, timeout: Duration, body: &str) -> Option<String> {
    let (port, token) = proof_parts(url)?;
    let answer = call_within(timeout, port, &token, "POST", "/api/auth/link", Some(body));
    if answer.is_err() {
        super::log_tray("link request failed");
    }
    Some(rewrite(url, Some(answer.ok()?)))
}

/// Whether the address has a `token` parameter.
pub(super) fn has_token(url: &str) -> bool {
    param_of(url, "token").is_some()
}

/// Swaps the `token` value of `url` for the one in the first address of the answer. Without a good answer, or
/// when the answer has no token, it removes the parameter. All other parts of `url` stay.
fn rewrite(url: &str, answer: Option<(u16, String)>) -> String {
    match answer.and_then(one_time_token) {
        Some(token) => with_token(url, Some(&token)),
        None => with_token(url, None),
    }
}

/// The token of the first address in a `200` answer of `POST /api/auth/link`.
fn one_time_token((code, body): (u16, String)) -> Option<String> {
    if code != 200 {
        return None;
    }
    let json: serde_json::Value = serde_json::from_str(&body).ok()?;
    param_of(json["urls"].get(0)?.as_str()?, "token")
}

/// The value of the query parameter `name`; the fragment is not part of the query.
fn param_of(url: &str, name: &str) -> Option<String> {
    let (_, query, _) = split(url);
    let prefix = format!("{name}=");
    query?
        .split('&')
        .find_map(|p| p.strip_prefix(&prefix))
        .map(str::to_string)
}

/// The port of the host part: `http://127.0.0.1:7070/...` gives 7070; no port gives 80.
fn port_of(url: &str) -> Option<u16> {
    let rest = url.split_once("://")?.1;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    match rest[..end].rsplit_once(':') {
        Some((_, port)) => port.parse().ok(),
        None => Some(80),
    }
}

/// Splits into the part before `?`, the query and the fragment (with its `#`).
fn split(url: &str) -> (&str, Option<&str>, &str) {
    let hash = url.find('#').unwrap_or(url.len());
    let (front, fragment) = url.split_at(hash);
    match front.split_once('?') {
        Some((base, query)) => (base, Some(query), fragment),
        None => (front, None, fragment),
    }
}

/// Sets the `token` value, or removes the parameter when `token` is `None`.
fn with_token(url: &str, token: Option<&str>) -> String {
    let (base, query, fragment) = split(url);
    let mut params: Vec<String> = Vec::new();
    for p in query.unwrap_or("").split('&').filter(|p| !p.is_empty()) {
        match (p.starts_with("token="), token) {
            (false, _) => params.push(p.to_string()),
            (true, Some(t)) => params.push(format!("token={t}")),
            (true, None) => {}
        }
    }
    let joined = params.join("&");
    match joined.is_empty() {
        true => format!("{base}{fragment}"),
        false => format!("{base}?{joined}{fragment}"),
    }
}

#[cfg(test)]
#[path = "browser_link_tests.rs"]
mod tests;
