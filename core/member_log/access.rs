//! Who may read the log of this device now. The settings replace the value; a transfer in progress learns it from
//! the counter.

use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::watch;

use crate::ports_sharing::types::Audience;
use crate::transport::net::PeerId;

#[derive(Clone)]
pub(crate) struct LogReaders {
    inner: Arc<Inner>,
}

struct Inner {
    value: Mutex<Option<Audience>>,
    replaced: watch::Sender<u64>,
}

impl LogReaders {
    pub(crate) fn new(value: Option<Audience>) -> LogReaders {
        LogReaders {
            inner: Arc::new(Inner {
                value: Mutex::new(value),
                replaced: watch::Sender::new(0),
            }),
        }
    }

    fn value(&self) -> MutexGuard<'_, Option<Audience>> {
        self.inner.value.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn set(&self, value: Option<Audience>) {
        let mut now = self.value();
        *now = value;
        self.inner.replaced.send_modify(|n| *n += 1);
    }

    /// The counter of replacements and the value, both under one lock: a change after the read is not lost.
    pub(crate) fn watch(&self) -> (watch::Receiver<u64>, Option<Audience>) {
        let now = self.value();
        (self.inner.replaced.subscribe(), now.clone())
    }

    pub(crate) fn allows(&self, peer: &PeerId) -> bool {
        self.value().as_ref().is_some_and(|a| a.includes(peer))
    }
}
