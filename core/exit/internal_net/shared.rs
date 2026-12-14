//! The internal network list shared between the exit and the live setting, and the system DNS lookup.

use std::future::Future;
use std::io;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use super::entry::InternalList;

/// How long the exit waits for the system DNS.
pub(in crate::exit) const SYSTEM_DNS_TIMEOUT: Duration = Duration::from_secs(5);

type Lookup = Arc<
    dyn Fn(String) -> Pin<Box<dyn Future<Output = io::Result<Vec<IpAddr>>> + Send>> + Send + Sync,
>;

/// The internal network list of the exit. Clones share one list, so a change made through any clone is seen by
/// all of them. An empty list (the default) means the feature is off.
#[derive(Clone)]
pub struct InternalNet {
    list: Arc<RwLock<Arc<InternalList>>>,
    lookup: Lookup,
}

impl Default for InternalNet {
    fn default() -> InternalNet {
        InternalNet::with_lookup(Arc::new(|name| Box::pin(system_lookup(name))))
    }
}

impl InternalNet {
    pub(super) fn with_lookup(lookup: Lookup) -> InternalNet {
        InternalNet {
            list: Arc::default(),
            lookup,
        }
    }

    /// The current list.
    pub(crate) fn current(&self) -> Arc<InternalList> {
        self.list
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Replaces the list; entries that are not valid are skipped.
    pub fn set(&self, entries: &[String]) {
        let list = Arc::new(InternalList::from_entries(entries));
        *self.list.write().unwrap_or_else(PoisonError::into_inner) = list;
    }

    /// The addresses of a name from the system DNS, IPv4 first. An empty answer is an error.
    pub(in crate::exit) async fn lookup(&self, name: &str) -> io::Result<Vec<IpAddr>> {
        let found = tokio::time::timeout(SYSTEM_DNS_TIMEOUT, (self.lookup)(name.to_string()))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "timed out"))??;
        match found.is_empty() {
            true => Err(io::Error::new(io::ErrorKind::NotFound, "no address")),
            false => Ok(found),
        }
    }
}

/// The addresses of a name from the system resolver, IPv4 first; no deadline of its own.
pub(crate) async fn system_lookup(name: String) -> io::Result<Vec<IpAddr>> {
    let mut ips: Vec<IpAddr> = tokio::net::lookup_host((name.as_str(), 0))
        .await?
        .map(|a| a.ip())
        .collect();
    ips.sort_by_key(IpAddr::is_ipv6);
    Ok(ips)
}
