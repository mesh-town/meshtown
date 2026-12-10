//! A hint for the settings page: the sites of the list whose private address no range of the list covers.
//! The exit refuses such an address, so the site would not open. The check only reports; it changes nothing.

use std::future::{poll_fn, Future};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::pin::Pin;
use std::task::Poll;

use serde::Serialize;

use super::entry::{normalize_entry, InternalList, PRIVATE_V4};
use super::shared::InternalNet;
use crate::exit::outbound::in_v4;

/// The most names the check looks up.
const MAX_NAMES: usize = 20;

/// A site with a private address that the list does not open, and the range that would open it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Uncovered {
    pub name: String,
    pub address: String,
    pub range: String,
}

impl InternalNet {
    /// The sites of `entries` (not the saved list) that have an address no range of `entries` covers.
    pub(crate) async fn uncovered(&self, entries: &[String]) -> Vec<Uncovered> {
        let net = self.clone();
        uncovered_with(entries, move |name| {
            let net = net.clone();
            async move { net.lookup(&name).await }
        })
        .await
    }
}

/// The same check with any lookup function; the names are looked up in parallel.
pub(super) async fn uncovered_with<F, Fut>(entries: &[String], lookup: F) -> Vec<Uncovered>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = io::Result<Vec<IpAddr>>>,
{
    let list = InternalList::from_entries(entries);
    let names = site_names(entries);
    let answers = join_all(names.iter().map(|name| lookup(name.clone())).collect()).await;
    let mut found = Vec::new();
    for (name, answer) in names.into_iter().zip(answers) {
        let addresses = answer.unwrap_or_default();
        found.extend(first_uncovered(&list, name, &addresses));
    }
    found
}

/// Polls all futures together and gives their outputs in the order of the futures.
async fn join_all<Fut: Future>(futures: Vec<Fut>) -> Vec<Fut::Output> {
    let mut pending: Vec<Pin<Box<Fut>>> = futures.into_iter().map(Box::pin).collect();
    let mut done: Vec<Option<Fut::Output>> = pending.iter().map(|_| None).collect();
    poll_fn(|cx| {
        for (future, slot) in pending.iter_mut().zip(done.iter_mut()) {
            if slot.is_none() {
                if let Poll::Ready(output) = future.as_mut().poll(cx) {
                    *slot = Some(output);
                }
            }
        }
        match done.iter().all(Option::is_some) {
            true => Poll::Ready(()),
            false => Poll::Pending,
        }
    })
    .await;
    done.into_iter().flatten().collect()
}

/// The names to look up: a wildcard gives its base name; ranges, invalid entries and repeats are skipped.
fn site_names(entries: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for stored in entries.iter().filter_map(|e| normalize_entry(e)) {
        let name = stored.strip_prefix("*.").unwrap_or(&stored).to_string();
        if !is_range(&name) && !names.contains(&name) {
            names.push(name);
        }
    }
    names.truncate(MAX_NAMES);
    names
}

fn is_range(text: &str) -> bool {
    text.contains('/') || text.parse::<Ipv4Addr>().is_ok()
}

fn first_uncovered(list: &InternalList, name: String, addresses: &[IpAddr]) -> Option<Uncovered> {
    let address = addresses
        .iter()
        .copied()
        .find(|&ip| is_private(ip) && !list.lifts(ip))?;
    Some(Uncovered {
        name,
        address: address.to_string(),
        range: suggested_range(address),
    })
}

/// Private addresses: the three IPv4 blocks a list range may lie in, and IPv6 unique local (`fc00::/7`).
fn is_private(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => PRIVATE_V4.iter().any(|&(net, len)| in_v4(v4, net, len)),
        IpAddr::V6(v6) => v6.segments()[0] & 0xfe00 == 0xfc00,
    }
}

/// The IPv4 `/24` or the IPv6 `/64` around the address.
fn suggested_range(ip: IpAddr) -> String {
    match ip.to_canonical() {
        IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            format!("{a}.{b}.{c}.0/24")
        }
        IpAddr::V6(v6) => {
            let [a, b, c, d, ..] = v6.segments();
            format!("{}/64", Ipv6Addr::new(a, b, c, d, 0, 0, 0, 0))
        }
    }
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
