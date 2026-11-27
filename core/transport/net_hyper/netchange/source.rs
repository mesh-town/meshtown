//! Source of network change events: the network fingerprint and a wrapper over `netwatch`.

use crate::iface_bind::{is_own_adapter, is_own_interface};
use crate::transport::net::stream::BoxFuture;
use n0_watcher::{Direct, Watcher};
use netwatch::interfaces::State;
use netwatch::netmon::Monitor;
use std::net::{IpAddr, Ipv4Addr};
use tokio::time::Instant;

/// What happened to the node's network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NetEvent {
    /// Address, default route or wake-up: there is a network, but a different one.
    Changed,
    /// No usable network is left.
    Lost,
}

/// Event source; `None` — the source ran dry.
pub(crate) trait NetEvents: Send {
    fn next(&mut self) -> BoxFuture<'_, Option<NetEvent>>;
    /// A fresh OS read (not the monitor's cached state); the event relative to the last known network, if any.
    fn recheck(&mut self) -> BoxFuture<'_, Option<NetEvent>>;
}

/// Network information used to decide whether it "really changed".
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fingerprint {
    addrs: Vec<Ipv4Addr>,
    route: String,
    woke: Option<Instant>,
}

fn usable(addr: &IpAddr) -> Option<Ipv4Addr> {
    match addr {
        IpAddr::V4(a) if !a.is_loopback() && !a.is_link_local() => Some(*a),
        _ => None,
    }
}

/// Network fingerprint; `None` — there is no network (no usable IPv4 address or default route).
pub(crate) fn fingerprint(
    addrs: impl IntoIterator<Item = IpAddr>,
    default_route: Option<&str>,
    woke: Option<Instant>,
) -> Option<Fingerprint> {
    let route = default_route?.to_string();
    let mut addrs: Vec<Ipv4Addr> = addrs.into_iter().filter_map(|a| usable(&a)).collect();
    addrs.sort();
    addrs.dedup();
    if addrs.is_empty() {
        return None;
    }
    Some(Fingerprint { addrs, route, woke })
}

pub(crate) fn net_event_between(
    prev: &Option<Fingerprint>,
    next: &Option<Fingerprint>,
) -> Option<NetEvent> {
    match (prev, next) {
        (Some(_), None) => Some(NetEvent::Lost),
        (None, Some(_)) => Some(NetEvent::Changed),
        (Some(a), Some(b)) if a != b => Some(NetEvent::Changed),
        _ => None,
    }
}

/// An interface that is up, with its addresses.
pub(crate) type Seen = (String, Vec<IpAddr>);

/// The fingerprint without the node's own tunnel adapter: its addresses are left out, and a default route through
/// it counts as the route of `prev` (the tunnel's coming up or going down is not a change of the network).
/// Another VPN's interface is counted like any other. Leaving the own adapters out never empties the fingerprint: when
/// no usable address is left, the adapters with the tunnel's address count like any other (a physical network that
/// happens to use that address is still a network).
pub(crate) fn fingerprint_without_own(
    seen: &[Seen],
    default_route: Option<&str>,
    woke: Option<Instant>,
    prev: Option<&Fingerprint>,
) -> Option<Fingerprint> {
    let route = route_before(default_route, prev);
    let others = seen
        .iter()
        .filter(|(name, addrs)| !is_own_interface(name, addrs));
    let without = fingerprint(others.flat_map(|(_, a)| a.iter().copied()), route, woke);
    without.or_else(|| {
        fingerprint(
            seen.iter().flat_map(|(_, a)| a.iter().copied()),
            route,
            woke,
        )
    })
}

// On Windows the route is the string "0.0.0.0" whatever the adapter, so only the addresses give the event there.
fn route_before<'a>(route: Option<&'a str>, prev: Option<&'a Fingerprint>) -> Option<&'a str> {
    match (route, prev) {
        (Some(name), Some(prev)) if is_own_adapter(name) => Some(prev.route.as_str()),
        _ => route,
    }
}

fn fingerprint_of_state(state: &State, prev: Option<&Fingerprint>) -> Option<Fingerprint> {
    let seen: Vec<Seen> = state
        .interfaces
        .values()
        .filter(|i| i.is_up())
        .map(|i| (i.name().to_string(), i.addrs().map(|n| n.addr()).collect()))
        .collect();
    let route = state.default_route_interface.as_deref();
    fingerprint_without_own(&seen, route, state.last_unsuspend, prev)
}

/// The real source: the `netwatch` interface monitor.
pub(crate) struct NetwatchSource {
    _monitor: Monitor,
    watcher: Direct<State>,
    prev: Option<Fingerprint>,
}

impl NetwatchSource {
    pub(crate) async fn start() -> Result<Self, String> {
        let monitor = Monitor::new().await.map_err(|e| e.to_string())?;
        let mut watcher = monitor.interface_state();
        let prev = fingerprint_of_state(&watcher.get(), None);
        Ok(Self {
            _monitor: monitor,
            watcher,
            prev,
        })
    }

    /// Compares the state with `prev` and remembers it; shared by `next` and `recheck`.
    fn event_from(&mut self, state: &State) -> Option<NetEvent> {
        let now = fingerprint_of_state(state, self.prev.as_ref());
        let event = net_event_between(&self.prev, &now);
        self.prev = now;
        event
    }

    async fn next_event(&mut self) -> Option<NetEvent> {
        loop {
            self.watcher.updated().await.ok()?;
            let state = self.watcher.get();
            if let Some(event) = self.event_from(&state) {
                return Some(event);
            }
        }
    }

    async fn recheck_event(&mut self) -> Option<NetEvent> {
        let state = State::new().await;
        self.event_from(&state)
    }
}

impl NetEvents for NetwatchSource {
    fn next(&mut self) -> BoxFuture<'_, Option<NetEvent>> {
        Box::pin(self.next_event())
    }
    fn recheck(&mut self) -> BoxFuture<'_, Option<NetEvent>> {
        Box::pin(self.recheck_event())
    }
}

#[cfg(test)]
#[path = "source_tests.rs"]
mod tests;
