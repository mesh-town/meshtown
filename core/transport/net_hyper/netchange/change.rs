//! What changed in the network: the reason that a `NetEvent::Changed` carries into the log.

use std::fmt;
use std::net::Ipv4Addr;

/// The first difference between two network fingerprints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Change {
    /// A network is back after none.
    Online { route: String },
    /// The default route moved to another interface.
    Route { from: String, to: String },
    /// The addresses of the default-route interface changed.
    Addrs {
        route: String,
        from: Vec<Ipv4Addr>,
        to: Vec<Ipv4Addr>,
    },
    /// The machine woke from sleep.
    Woke,
}

fn list(addrs: &[Ipv4Addr]) -> String {
    let names: Vec<String> = addrs.iter().map(|a| a.to_string()).collect();
    format!("[{}]", names.join(", "))
}

impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Change::Online { route } => write!(f, "network is back on {route}"),
            Change::Route { from, to } => write!(f, "default route {from} -> {to}"),
            Change::Addrs { route, from, to } => write!(
                f,
                "addresses of {route} changed from {} to {}",
                list(from),
                list(to)
            ),
            Change::Woke => write!(f, "woke from sleep"),
        }
    }
}

#[cfg(test)]
#[path = "change_tests.rs"]
mod tests;
