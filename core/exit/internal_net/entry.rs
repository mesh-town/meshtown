//! One entry of the internal network list: a site (`wiki.corp.example`, `*.corp.example`) or an IPv4 address
//! range inside 10/8, 172.16/12 or 192.168/16 (`10.20.0.0/16`, `10.20.1.5`).

use std::net::{IpAddr, Ipv4Addr};

use crate::exit::outbound::in_v4;

/// The private networks a range must lie in.
pub(super) const PRIVATE_V4: [(Ipv4Addr, u8); 3] = [
    (Ipv4Addr::new(10, 0, 0, 0), 8),
    (Ipv4Addr::new(172, 16, 0, 0), 12),
    (Ipv4Addr::new(192, 168, 0, 0), 16),
];

const MAX_NAME_LEN: usize = 253;
const MAX_LABEL_LEN: usize = 63;

/// A parsed entry.
enum Entry {
    Exact(String),
    /// The names below a domain, as `.corp.example`.
    Below(String),
    Range(Ipv4Addr, u8),
}

/// The stored form of an entry, or `None` when the entry is not valid.
pub(crate) fn normalize_entry(raw: &str) -> Option<String> {
    Some(match parse(raw)? {
        Entry::Exact(name) => name,
        Entry::Below(suffix) => format!("*{suffix}"),
        Entry::Range(net, 32) => net.to_string(),
        Entry::Range(net, len) => format!("{net}/{len}"),
    })
}

fn parse(raw: &str) -> Option<Entry> {
    if let Some(range) = parse_range(raw) {
        return range;
    }
    let lower = raw.to_ascii_lowercase();
    let name = lower.strip_suffix('.').unwrap_or(&lower);
    if name.len() > MAX_NAME_LEN {
        return None;
    }
    match name.strip_prefix("*.") {
        Some(rest) => below(rest),
        None => labels_ok(name, 1).then(|| Entry::Exact(name.to_string())),
    }
}

fn below(rest: &str) -> Option<Entry> {
    labels_ok(rest, 2).then(|| Entry::Below(format!(".{rest}")))
}

fn labels_ok(name: &str, at_least: usize) -> bool {
    let labels: Vec<&str> = name.split('.').collect();
    labels.len() >= at_least && labels.iter().all(|l| label_ok(l))
}

fn label_ok(label: &str) -> bool {
    (1..=MAX_LABEL_LEN).contains(&label.len())
        && label
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `None` — the text is not an IPv4 address with an optional length; `Some(None)` — it is one, but not allowed.
fn parse_range(raw: &str) -> Option<Option<Entry>> {
    let (addr, len) = match raw.split_once('/') {
        Some((addr, len)) => (addr, Some(len)),
        None => (raw, None),
    };
    let ip: Ipv4Addr = addr.parse().ok()?;
    let len = match len {
        None => Some(32),
        Some(l) if l.bytes().all(|b| b.is_ascii_digit()) => l.parse::<u8>().ok(),
        Some(_) => None,
    };
    Some(len.and_then(|len| private_range(ip, len)))
}

fn private_range(ip: Ipv4Addr, len: u8) -> Option<Entry> {
    if len > 32 {
        return None;
    }
    let mask = u32::MAX.checked_shl(32 - u32::from(len)).unwrap_or(0);
    let net = Ipv4Addr::from(u32::from(ip) & mask);
    let inside = PRIVATE_V4
        .iter()
        .any(|&(block, block_len)| len >= block_len && in_v4(net, block, block_len));
    inside.then_some(Entry::Range(net, len))
}

/// The parsed list: what a name or an address is tested against.
#[derive(Default)]
pub(crate) struct InternalList {
    names: Vec<Entry>,
    ranges: Vec<(Ipv4Addr, u8)>,
}

impl InternalList {
    /// The list of the valid entries; the others are skipped.
    pub(crate) fn from_entries(entries: &[String]) -> InternalList {
        let mut list = InternalList::default();
        for entry in entries.iter().filter_map(|e| parse(e)) {
            match entry {
                Entry::Range(net, len) => list.ranges.push((net, len)),
                site => list.names.push(site),
            }
        }
        list
    }

    /// Whether the name is in the list. Case and one trailing dot do not matter; a name with other
    /// characters than letters, digits, `-` and `.` is never in the list.
    pub(crate) fn matches_name(&self, name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        let name = lower.strip_suffix('.').unwrap_or(&lower);
        let plain = name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.');
        plain && self.names.iter().any(|e| name_is(e, name))
    }

    /// Whether the list opens the address (IPv4 only; an IPv4-mapped IPv6 address counts as IPv4).
    pub(crate) fn lifts(&self, ip: IpAddr) -> bool {
        match ip.to_canonical() {
            IpAddr::V4(v4) => self.ranges.iter().any(|&(net, len)| in_v4(v4, net, len)),
            IpAddr::V6(_) => false,
        }
    }
}

fn name_is(entry: &Entry, name: &str) -> bool {
    match entry {
        Entry::Exact(exact) => exact == name,
        Entry::Below(suffix) => name
            .strip_suffix(suffix.as_str())
            .is_some_and(|head| head.split('.').all(|l| !l.is_empty())),
        Entry::Range(..) => false,
    }
}

#[cfg(test)]
#[path = "entry_tests.rs"]
mod tests;
