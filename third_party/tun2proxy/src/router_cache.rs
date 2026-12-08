//! A short-lived memory of router answers, so that sessions of one application socket look up their route once.

use crate::router::{Proto, SessionRouter};
use socks5_impl::UserKey;
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

const TTL: Duration = Duration::from_secs(2);
const MAX_ENTRIES: usize = 4096;

type Clock = Box<dyn Fn() -> Instant + Send + Sync>;
type Entry = (Option<UserKey>, Instant);
type Key = (SocketAddr, Proto);

enum Flight {
    Pending,
    Done(Option<UserKey>),
    Failed,
}

/// One lookup in progress; the requests for the same key wait for its answer instead of asking the router again.
struct Slot {
    state: Mutex<Flight>,
    ready: Condvar,
}

/// The leader of a lookup. When it ends without an answer (the router panics), the waiting requests ask on their own.
struct Leader<'a> {
    cache: &'a CachedRouter,
    key: Key,
    slot: Arc<Slot>,
}

impl Leader<'_> {
    fn finish(&self, state: Flight) {
        let mut inflight = self.cache.inflight.lock().unwrap_or_else(|e| e.into_inner());
        inflight.remove(&self.key);
        *self.slot.state.lock().unwrap_or_else(|e| e.into_inner()) = state;
        self.slot.ready.notify_all();
    }
}

impl Drop for Leader<'_> {
    fn drop(&mut self) {
        let pending = matches!(*self.slot.state.lock().unwrap_or_else(|e| e.into_inner()), Flight::Pending);
        if pending {
            self.finish(Flight::Failed);
        }
    }
}

/// Wraps a router and remembers each answer per `(source address, protocol)` for [`TTL`], counted from the start of
/// the lookup (a slow lookup does not extend the entry).
pub(crate) struct CachedRouter {
    inner: Arc<dyn SessionRouter>,
    now: Clock,
    seen: Mutex<HashMap<Key, Entry>>,
    inflight: Mutex<HashMap<Key, Arc<Slot>>>,
}

impl CachedRouter {
    pub(crate) fn new(inner: Arc<dyn SessionRouter>) -> Self {
        Self::with_clock(inner, Box::new(Instant::now))
    }

    pub(crate) fn with_clock(inner: Arc<dyn SessionRouter>, now: Clock) -> Self {
        Self {
            inner,
            now,
            seen: Mutex::new(HashMap::new()),
            inflight: Mutex::new(HashMap::new()),
        }
    }

    fn fresh(&self, key: &Key, now: Instant) -> Option<Option<UserKey>> {
        let seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        let (answer, at) = seen.get(key)?;
        (now.saturating_duration_since(*at) < TTL).then(|| answer.clone())
    }

    fn store(&self, key: Key, entry: Entry, now: Instant) {
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        if seen.len() >= MAX_ENTRIES && !seen.contains_key(&key) {
            seen.retain(|_, (_, at)| now.saturating_duration_since(*at) < TTL);
            if seen.len() >= MAX_ENTRIES {
                seen.clear();
            }
        }
        seen.insert(key, entry);
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
}

impl SessionRouter for CachedRouter {
    fn credentials(&self, src: SocketAddr, proto: Proto) -> Option<UserKey> {
        // One TCP session is one connection with its own local port, so a repeat of the port within the
        // lifetime of an entry is another socket, often of another program: caching would only risk a wrong route.
        if proto == Proto::Tcp {
            return self.inner.credentials(src, proto);
        }
        let key = (src, proto);
        let started = (self.now)();
        let slot = match self.join_or_lead(key, started) {
            Join::Cached(answer) => return answer,
            Join::Wait(slot) => return self.wait_for(slot, src, proto),
            Join::Lead(slot) => slot,
        };
        let leader = Leader { cache: self, key, slot };
        let answer = self.inner.credentials(src, proto);
        self.store(key, (answer.clone(), started), (self.now)());
        leader.finish(Flight::Done(answer.clone()));
        answer
    }
}

enum Join {
    Cached(Option<UserKey>),
    Wait(Arc<Slot>),
    Lead(Arc<Slot>),
}

impl CachedRouter {
    /// Under one lock: a fresh answer, the lookup in progress, or the lead of a new lookup.
    fn join_or_lead(&self, key: Key, now: Instant) -> Join {
        let mut inflight = self.inflight.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(answer) = self.fresh(&key, now) {
            return Join::Cached(answer);
        }
        if let Some(slot) = inflight.get(&key) {
            return Join::Wait(slot.clone());
        }
        let slot = Arc::new(Slot {
            state: Mutex::new(Flight::Pending),
            ready: Condvar::new(),
        });
        inflight.insert(key, slot.clone());
        Join::Lead(slot)
    }

    /// Waits for the lookup in progress. Without its answer, asks the router itself.
    fn wait_for(&self, slot: Arc<Slot>, src: SocketAddr, proto: Proto) -> Option<UserKey> {
        let mut state = slot.state.lock().unwrap_or_else(|e| e.into_inner());
        while matches!(*state, Flight::Pending) {
            state = slot.ready.wait(state).unwrap_or_else(|e| e.into_inner());
        }
        match &*state {
            Flight::Done(answer) => answer.clone(),
            _ => self.inner.credentials(src, proto),
        }
    }
}

#[cfg(test)]
#[path = "router_cache_tests.rs"]
mod tests;
