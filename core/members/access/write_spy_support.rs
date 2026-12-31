//! A replica for tests: logs the own writes, refuses those under a chosen key prefix and slows down
//! those under another; all other calls go to the inner replica.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;

use crate::transport::net::stream::BoxFuture;
use crate::transport::net::{NetError, NetResult, PeerId, Replica, ReplicaEntry};
use crate::transport::net::{ReplicaEvent, ReplicaId};

/// The kind of a logged write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Write {
    Set,
    SetAfter,
    SetAt,
    Del,
}

pub(crate) struct WriteSpy {
    inner: Arc<dyn Replica>,
    log: Mutex<Vec<(Write, Vec<u8>)>>,
    /// Writes under this key prefix fail and are not logged.
    refused: Mutex<Option<Vec<u8>>>,
    /// A removal of a key passes the refusal.
    dels_pass: AtomicBool,
    /// Writes under this key prefix sleep before they are written.
    delayed: Mutex<Option<Vec<u8>>>,
}

const DELAY: Duration = Duration::from_millis(50);

impl WriteSpy {
    pub(crate) fn new(inner: Arc<dyn Replica>) -> Self {
        Self {
            inner,
            log: Mutex::new(Vec::new()),
            refused: Mutex::new(None),
            dels_pass: AtomicBool::new(false),
            delayed: Mutex::new(None),
        }
    }

    pub(crate) fn refuse(&self, prefix: &[u8]) {
        *self.refused.lock().unwrap() = Some(prefix.to_vec());
    }

    /// Refuses the values under the prefix; a removal of a key passes.
    pub(crate) fn refuse_values(&self, prefix: &[u8]) {
        self.dels_pass.store(true, Ordering::SeqCst);
        self.refuse(prefix);
    }

    pub(crate) fn allow(&self) {
        *self.refused.lock().unwrap() = None;
    }

    pub(crate) fn delay(&self, prefix: &[u8]) {
        *self.delayed.lock().unwrap() = Some(prefix.to_vec());
    }

    async fn pause(&self, key: &[u8]) {
        let slow = self.delayed.lock().unwrap().clone();
        if slow.is_some_and(|p| key.starts_with(&p)) {
            tokio::time::sleep(DELAY).await;
        }
    }

    pub(crate) fn writes(&self) -> Vec<(Write, Vec<u8>)> {
        self.log.lock().unwrap().clone()
    }

    pub(crate) fn keys(&self) -> Vec<Vec<u8>> {
        self.writes().into_iter().map(|(_, key)| key).collect()
    }

    fn note(&self, kind: Write, key: &[u8]) -> NetResult<()> {
        let refused = self.refused.lock().unwrap();
        let passes = kind == Write::Del && self.dels_pass.load(Ordering::SeqCst);
        if !passes && refused.as_deref().is_some_and(|p| key.starts_with(p)) {
            return Err(NetError::Config("disk is full".into()));
        }
        self.log.lock().unwrap().push((kind, key.to_vec()));
        Ok(())
    }
}

fn failed<'a>(e: NetError) -> BoxFuture<'a, NetResult<()>> {
    Box::pin(async move { Err(e) })
}

impl Replica for WriteSpy {
    fn id(&self) -> ReplicaId {
        self.inner.id()
    }

    fn me(&self) -> PeerId {
        self.inner.me()
    }

    fn set_own(&self, key: &[u8], value: Bytes) -> BoxFuture<'_, NetResult<()>> {
        if let Err(e) = self.note(Write::Set, key) {
            return failed(e);
        }
        let key = key.to_vec();
        Box::pin(async move {
            self.pause(&key).await;
            self.inner.set_own(&key, value).await
        })
    }

    fn set_own_after(
        &self,
        key: &[u8],
        value: Bytes,
        not_before: u64,
    ) -> BoxFuture<'_, NetResult<()>> {
        if let Err(e) = self.note(Write::SetAfter, key) {
            return failed(e);
        }
        let key = key.to_vec();
        Box::pin(async move {
            self.pause(&key).await;
            self.inner.set_own_after(&key, value, not_before).await
        })
    }

    fn set_own_at(&self, key: &[u8], value: Bytes, ts_micros: u64) -> BoxFuture<'_, NetResult<()>> {
        if let Err(e) = self.note(Write::SetAt, key) {
            return failed(e);
        }
        let key = key.to_vec();
        Box::pin(async move {
            self.pause(&key).await;
            self.inner.set_own_at(&key, value, ts_micros).await
        })
    }

    fn del_own(&self, key: &[u8]) -> BoxFuture<'_, NetResult<()>> {
        if let Err(e) = self.note(Write::Del, key) {
            return failed(e);
        }
        self.inner.del_own(key)
    }

    fn get(&self, author: PeerId, key: &[u8]) -> BoxFuture<'_, NetResult<Option<ReplicaEntry>>> {
        self.inner.get(author, key)
    }

    fn scan(&self, prefix: &[u8]) -> BoxFuture<'_, NetResult<Vec<ReplicaEntry>>> {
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
