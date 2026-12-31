//! A replica for tests: at one chosen `scan` of a prefix the scan fails or a change happens first;
//! all other calls go to the inner replica.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use bytes::Bytes;

use crate::transport::net::stream::BoxFuture;
use crate::transport::net::{NetError, NetResult, PeerId, Replica, ReplicaEntry};
use crate::transport::net::{ReplicaEvent, ReplicaId};

pub(crate) struct FailingScan {
    inner: Arc<dyn Replica>,
    prefix: &'static [u8],
    /// The number of the matching scan that fails, from 1.
    fail_at: usize,
    pub(crate) matched: AtomicUsize,
    /// Runs before the chosen scan instead of its failure.
    change: Option<Box<dyn Fn() + Send + Sync>>,
}

impl FailingScan {
    pub(crate) fn new(inner: Arc<dyn Replica>, prefix: &'static [u8], fail_at: usize) -> Self {
        let matched = AtomicUsize::new(0);
        Self {
            inner,
            prefix,
            fail_at,
            matched,
            change: None,
        }
    }

    pub(crate) fn changing(mut self, change: impl Fn() + Send + Sync + 'static) -> Self {
        self.change = Some(Box::new(change));
        self
    }

    fn fails_now(&self, prefix: &[u8]) -> bool {
        if !self.fails(prefix) {
            return false;
        }
        let Some(change) = &self.change else {
            return true;
        };
        change();
        false
    }

    fn fails(&self, prefix: &[u8]) -> bool {
        if !prefix.starts_with(self.prefix) {
            return false;
        }
        self.matched.fetch_add(1, Ordering::SeqCst) + 1 == self.fail_at
    }
}

impl Replica for FailingScan {
    fn id(&self) -> ReplicaId {
        self.inner.id()
    }

    fn me(&self) -> PeerId {
        self.inner.me()
    }

    fn set_own(&self, key: &[u8], value: Bytes) -> BoxFuture<'_, NetResult<()>> {
        self.inner.set_own(key, value)
    }

    fn set_own_after(
        &self,
        key: &[u8],
        value: Bytes,
        not_before: u64,
    ) -> BoxFuture<'_, NetResult<()>> {
        self.inner.set_own_after(key, value, not_before)
    }

    fn set_own_at(&self, key: &[u8], value: Bytes, ts_micros: u64) -> BoxFuture<'_, NetResult<()>> {
        self.inner.set_own_at(key, value, ts_micros)
    }

    fn del_own(&self, key: &[u8]) -> BoxFuture<'_, NetResult<()>> {
        self.inner.del_own(key)
    }

    fn get(&self, author: PeerId, key: &[u8]) -> BoxFuture<'_, NetResult<Option<ReplicaEntry>>> {
        self.inner.get(author, key)
    }

    fn scan(&self, prefix: &[u8]) -> BoxFuture<'_, NetResult<Vec<ReplicaEntry>>> {
        if self.fails_now(prefix) {
            return Box::pin(async { Err(NetError::Config("scan failed".into())) });
        }
        self.inner.scan(prefix)
    }

    fn latest_per_key(&self, prefix: &[u8]) -> BoxFuture<'_, NetResult<Vec<ReplicaEntry>>> {
        self.inner.latest_per_key(prefix)
    }

    fn subscribe(&self) -> tokio::sync::broadcast::Receiver<ReplicaEvent> {
        self.inner.subscribe()
    }

    fn start_sync(&self) -> BoxFuture<'_, NetResult<()>> {
        self.inner.start_sync()
    }

    fn sync_with(&self, peer: PeerId) -> BoxFuture<'_, NetResult<()>> {
        self.inner.sync_with(peer)
    }
}
