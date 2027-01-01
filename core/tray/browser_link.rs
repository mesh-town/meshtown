//! The address the tray gives to the browser. The address of a page carries the permanent token. The browser
//! must not get it: it stays in history and in the process list. The tray asks the node for a one-time link and
//! puts that token in the address. If the node gives no link, the address has no token and the page asks for a sign-in.

use std::time::Duration;

use crate::web_gui::probe::{call_within, node_proves_token};

const ASK_TIMEOUT: Duration = Duration::from_secs(2);

/// The address for the browser. It never holds the permanent token. The call blocks for at most two seconds.
pub(crate) fn for_browser(url: &str) -> String {
    let Some(token) = param_of(url, "token") else {
        return url.to_string();
    };
    let Some(port) = port_of(url) else {
        return rewrite(url, None);
    };
    let answer = call_within(
        ASK_TIMEOUT,
        port,
        &token,
        "POST",
        "/api/auth/link",
        Some("{}"),
    );
    if answer.is_err() {
        super::log_tray("link request failed");
    }
    rewrite(url, answer.ok())
}

/// The address for the desktop window. It keeps the token only when the node on the port proves that it
/// knows the token. The call blocks for at most one second.
pub(crate) fn for_window(url: &str) -> String {
    let Some(token) = param_of(url, "token") else {
        return url.to_string();
    };
    match port_of(url).is_some_and(|port| node_proves_token(port, &token)) {
        true => url.to_string(),
        false => rewrite(url, None),
    }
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
