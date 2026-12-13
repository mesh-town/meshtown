//! Site types: a name the owner opens to the network, the list entry a guest agreed to use, the check state
//! of a row, and the one function that decides whether a name is allowed.

use std::net::IpAddr;

use crate::exit::internal_net::normalize_entry;
use crate::ports_sharing::types::Audience;
use crate::transport::net::PeerId;

/// A site has no more ports than this.
pub const MAX_SITE_PORTS: usize = 16;

/// A site of this node: a name, the TCP ports the owner opens, and who may use it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub name: String,
    pub ports: Vec<u16>,
    pub audience: Audience,
}

/// A site a guest agreed to use: the name and the node that owns it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsedSite {
    pub name: String,
    pub node: PeerId,
}

/// Result of the last check of a site row on the owner's side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SiteState {
    /// Not checked.
    #[default]
    Unknown,
    /// The name leads to an address that answers.
    Ok,
    /// The name leads only to addresses that are closed.
    ClosedAddress,
    /// The name has no address, or the address does not answer.
    NoAnswer,
}

impl SiteState {
    /// The text of the state in the page snapshot.
    pub fn as_str(self) -> &'static str {
        match self {
            SiteState::Unknown => "unknown",
            SiteState::Ok => "ok",
            SiteState::ClosedAddress => "closed_address",
            SiteState::NoAnswer => "no_answer",
        }
    }
}

/// The stored form of a site name, or `None` when the name is not allowed. The name is ASCII; letters become
/// lower case and one dot at the end is dropped. The labels follow the rules of the internal network list;
/// a dot inside is not required. An IP address, `localhost`, `meshtown` and the names below them are refused.
/// Every place that reads a name (file, entry, frame, request) calls this function.
pub fn site_name(raw: &str) -> Option<String> {
    let name = normalize_entry(raw)?;
    let plain = !name.contains(['/', '*']) && name.parse::<IpAddr>().is_err();
    (plain && !reserved(&name) && !numeric_tail(&name)).then_some(name)
}

/// Browsers read a name with a number or a hex number as last label as an address.
fn numeric_tail(name: &str) -> bool {
    let last = name.rsplit('.').next().unwrap_or("");
    let hex = last
        .strip_prefix("0x")
        .is_some_and(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
    last.bytes().all(|b| b.is_ascii_digit()) || hex
}

fn reserved(name: &str) -> bool {
    ["localhost", "meshtown"]
        .iter()
        .any(|r| name == *r || name.ends_with(&format!(".{r}")))
}

#[cfg(test)]
#[path = "types_tests.rs"]
mod tests;
