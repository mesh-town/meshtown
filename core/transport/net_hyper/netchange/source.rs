//! Source of network change events: the network fingerprint and a wrapper over `netwatch`.

use super::change::Change;
use super::phone_route::route_of;
use crate::iface_bind::{is_own_adapter, is_own_interface};
use crate::transport::net::stream::BoxFuture;
use n0_watcher::{Direct, Watcher};
use netwatch::interfaces::State;
use netwatch::netmon::Monitor;
use std::net::{IpAddr, Ipv4Addr};
use tokio::time::Instant;

/// What happened to the node's network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NetEvent {
    /// Address, default route or wake-up: there is a network, but a different one.
    Changed(Change),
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

pub(super) fn usable(addr: &IpAddr) -> Option<Ipv4Addr> {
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
        (None, Some(b)) => Some(NetEvent::Changed(Change::Online {
            route: b.route.clone(),
        })),
        (Some(a), Some(b)) => change_between(a, b).map(NetEvent::Changed),
        _ => None,
    }
}

/// The first difference, in the order: route, addresses, wake-up.
fn change_between(a: &Fingerprint, b: &Fingerprint) -> Option<Change> {
    if a.route != b.route {
        return Some(Change::Route {
            from: a.route.clone(),
            to: b.route.clone(),
        });
    }
    if a.addrs != b.addrs {
        return Some(Change::Addrs {
            route: b.route.clone(),
            from: a.addrs.clone(),
            to: b.addrs.clone(),
        });
    }
    (a.woke != b.woke).then_some(Change::Woke)
}

/// An interface that is up, with its addresses.
pub(crate) type Seen = (String, Vec<IpAddr>);

/// The fingerprint of the network. The default-route interface alone gives the addresses: an interface that
/// comes and goes beside it (a bridge, a container, another VPN) is not a change of the network. The node's own
/// tunnel adapter is left out, and a default route through it counts as the route of `prev`.
/// Without such an interface (on Windows the route is not an interface name; the interface has no usable IPv4
/// address; the route is the own adapter) the addresses of all interfaces but the own ones count. When none is
/// left, the own ones count too (a physical network that happens to use the tunnel's address is still a network).
pub(crate) fn fingerprint_without_own(
    seen: &[Seen],
    default_route: Option<&str>,
    woke: Option<Instant>,
    prev: Option<&Fingerprint>,
) -> Option<Fingerprint> {
    let route = route_before(default_route, prev);
    route_interface_only(seen, route, woke)
        .or_else(|| not_own(seen, route, woke))
        .or_else(|| {
            let all = seen.iter().flat_map(|(_, a)| a.iter().copied());
            fingerprint(all, route, woke)
        })
}

/// The addresses of the interface named by the route, if it is there and is not an own one.
fn route_interface_only(
    seen: &[Seen],
    route: Option<&str>,
    woke: Option<Instant>,
) -> Option<Fingerprint> {
    let name = route?;
    let (_, addrs) = seen
        .iter()
        .find(|(n, a)| n == name && !is_own_interface(n, a))?;
    fingerprint(addrs.iter().copied(), route, woke)
}

fn not_own(seen: &[Seen], route: Option<&str>, woke: Option<Instant>) -> Option<Fingerprint> {
    let others = seen
        .iter()
        .filter(|(name, addrs)| !is_own_interface(name, addrs));
    fingerprint(others.flat_map(|(_, a)| a.iter().copied()), route, woke)
}

// On Windows the route is the string "0.0.0.0" whatever the adapter, so only the addresses give the event there.
fn route_before<'a>(route: Option<&'a str>, prev: Option<&'a Fingerprint>) -> Option<&'a str> {
    match (route, prev) {
        (Some(name), Some(prev)) if is_own_adapter(name) => Some(prev.route.as_str()),
        _ => route,
    }
}

fn seen_of_state(state: &State) -> Vec<Seen> {
    state
        .interfaces
        .values()
        .filter(|i| i.is_up())
        .map(|i| (i.name().to_string(), i.addrs().map(|n| n.addr()).collect()))
        .collect()
}

/// The last known network; each reading gives the event relative to it, if any.
pub(crate) struct Tracker {
    phone: bool,
    prev: Option<Fingerprint>,
}

impl Tracker {
    /// Starts from a reading; no event. On a `phone`, a reading without a route takes the physical interface.
    pub(crate) fn new(
        seen: &[Seen],
        route: Option<&str>,
        woke: Option<Instant>,
        phone: bool,
    ) -> Self {
        let route = route_of(route, seen, phone);
        Self {
            phone,
            prev: fingerprint_without_own(seen, route, woke, None),
        }
    }

    /// Compares a reading with the last one and remembers it.
    pub(crate) fn step(
        &mut self,
        seen: &[Seen],
        route: Option<&str>,
        woke: Option<Instant>,
    ) -> Option<NetEvent> {
        let route = route_of(route, seen, self.phone);
        let now = fingerprint_without_own(seen, route, woke, self.prev.as_ref());
        let event = net_event_between(&self.prev, &now);
        self.prev = now;
        event
    }

    fn step_state(&mut self, state: &State) -> Option<NetEvent> {
        let route = state.default_route_interface.as_deref();
        self.step(&seen_of_state(state), route, state.last_unsuspend)
    }
}

/// Whether the node runs on a phone.
const PHONE: bool = cfg!(target_os = "ios");

/// The real source: the `netwatch` interface monitor.
pub(crate) struct NetwatchSource {
    _monitor: Monitor,
    watcher: Direct<State>,
    tracker: Tracker,
}

impl NetwatchSource {
    pub(crate) async fn start() -> Result<Self, String> {
        let monitor = Monitor::new().await.map_err(|e| e.to_string())?;
        let mut watcher = monitor.interface_state();
        let state = watcher.get();
        let route = state.default_route_interface.as_deref();
        let seen = seen_of_state(&state);
        let tracker = Tracker::new(&seen, route, state.last_unsuspend, PHONE);
        Ok(Self {
            _monitor: monitor,
            watcher,
            tracker,
        })
    }

    async fn next_event(&mut self) -> Option<NetEvent> {
        loop {
            self.watcher.updated().await.ok()?;
            let state = self.watcher.get();
            if let Some(event) = self.tracker.step_state(&state) {
                return Some(event);
            }
        }
    }

    async fn recheck_event(&mut self) -> Option<NetEvent> {
        let state = State::new().await;
        self.tracker.step_state(&state)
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

#[cfg(test)]
#[path = "source_own_tests.rs"]
mod own_tests;
