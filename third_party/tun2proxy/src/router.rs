//! Per-session routing: which SOCKS credentials a session's proxy handshake uses, decided by the session's source address.

use socks5_impl::UserKey;
use std::{collections::HashMap, net::SocketAddr, sync::Arc, sync::Mutex};

/// The transport of a session, as the router sees it.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum Proto {
    Tcp,
    Udp,
}

/// Decides, per new session, which credentials its handshake with the proxy carries.
pub trait SessionRouter: Send + Sync {
    /// `src` is the application's side of the session (the address that sent the first packet into the tunnel).
    /// `None` keeps the credentials from the command line.
    fn credentials(&self, src: SocketAddr, proto: Proto) -> Option<UserKey>;
}

/// The router that never overrides anything: what `run` uses.
pub(crate) struct NoRouter;

impl SessionRouter for NoRouter {
    fn credentials(&self, _src: SocketAddr, _proto: Proto) -> Option<UserKey> {
        None
    }
}

type Key = Option<(String, String)>;

/// One value per distinct credentials, built on first use: the managers (and the UDP gateway clients with their
/// connection pools) of different credentials never share state.
pub(crate) struct KeyedSet<T: ?Sized> {
    build: Box<dyn Fn(Option<UserKey>) -> Arc<T> + Send + Sync>,
    made: Mutex<HashMap<Key, Arc<T>>>,
}

impl<T: ?Sized> KeyedSet<T> {
    pub(crate) fn new(build: impl Fn(Option<UserKey>) -> Arc<T> + Send + Sync + 'static) -> Self {
        Self {
            build: Box::new(build),
            made: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn get(&self, key: Option<UserKey>) -> Arc<T> {
        let id = key.as_ref().map(|k| (k.username.clone(), k.password.clone()));
        let mut made = self.made.lock().unwrap_or_else(|e| e.into_inner());
        made.entry(id).or_insert_with(|| (self.build)(key)).clone()
    }
}

#[cfg(test)]
#[path = "router_tests.rs"]
mod tests;
