//! A short-lived memory of router answers, so that sessions of one application socket look up their route once.

use crate::router::{Proto, SessionRouter};
use socks5_impl::UserKey;
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const TTL: Duration = Duration::from_secs(2);
const MAX_ENTRIES: usize = 4096;

type Clock = Box<dyn Fn() -> Instant + Send + Sync>;
type Entry = (Option<UserKey>, Instant);

/// Wraps a router and remembers each answer per `(source address, protocol)` for [`TTL`], counted from the start of
/// the lookup (a slow lookup does not extend the entry).
pub(crate) struct CachedRouter {
    inner: Arc<dyn SessionRouter>,
    now: Clock,
    seen: Mutex<HashMap<(SocketAddr, Proto), Entry>>,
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
        }
    }

    fn fresh(&self, key: &(SocketAddr, Proto), now: Instant) -> Option<Option<UserKey>> {
        let seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        let (answer, at) = seen.get(key)?;
        (now.saturating_duration_since(*at) < TTL).then(|| answer.clone())
    }

    fn store(&self, key: (SocketAddr, Proto), entry: Entry, now: Instant) {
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
        if let Some(answer) = self.fresh(&key, started) {
            return answer;
        }
        let answer = self.inner.credentials(src, proto);
        self.store(key, (answer.clone(), started), (self.now)());
        answer
    }
}

#[cfg(test)]
#[path = "router_cache_tests.rs"]
mod tests;
