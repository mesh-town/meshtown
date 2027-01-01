//! The navigation rule of the window: only `http://127.0.0.1:<port>/…` with the port of the first
//! `open` line stays in the window. Everything else goes to the system browser.
//!
//! The check compares the whole authority text, so `http://127.0.0.1:7777@evil.example/` is not allowed.

use crate::command::Command;

/// The only origin the window may show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin {
    port: u16,
}

impl Origin {
    /// The origin of the first command. Only `open` gives one.
    pub fn from_first_command(command: &Command) -> Option<Origin> {
        match command {
            Command::Open(url) => Origin::parse(url),
            Command::Load(_) | Command::Show | Command::Proven => None,
        }
    }

    /// The origin of a loopback address, or `None` for any other address.
    pub fn parse(url: &str) -> Option<Origin> {
        if url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
        {
            return None;
        }
        let rest = url.strip_prefix("http://")?;
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let digits = rest[..end].strip_prefix("127.0.0.1:")?;
        let port: u16 = digits.parse().ok()?;
        (port != 0 && port.to_string() == digits).then_some(Origin { port })
    }

    /// True when the window may load `url`.
    pub fn allows(&self, url: &str) -> bool {
        Origin::parse(url) == Some(*self)
    }
}

/// True for an address the system browser may open: only plain web links.
pub fn is_web_link(url: &str) -> bool {
    let plain = !url.chars().any(|c| c.is_control() || c.is_whitespace());
    plain && (url.starts_with("http://") || url.starts_with("https://"))
}

/// The navigation decision: true keeps `url` in the window. Any other address goes to `out` (the browser)
/// and the window stays where it is.
pub fn route(origin: Origin, url: &str, out: impl FnOnce(&str)) -> bool {
    if origin.allows(url) {
        return true;
    }
    out(url);
    false
}

/// The decision for a request of a new window: an own address loads in this window (`inside`), any
/// other address goes to the browser (`out`). The request itself is always denied.
pub fn new_window(origin: Origin, url: &str, inside: impl FnOnce(&str), out: impl FnOnce(&str)) {
    if origin.allows(url) {
        inside(url);
    } else {
        out(url);
    }
}

#[cfg(test)]
#[path = "nav_tests.rs"]
mod tests;
