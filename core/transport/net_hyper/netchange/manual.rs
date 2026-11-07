//! Event source that adds hand-raised events (a changed tunnel interface) to the OS one.

use super::source::{NetEvent, NetEvents};
use crate::transport::net::stream::BoxFuture;
use tokio::sync::mpsc::UnboundedReceiver;

/// The OS source (if it came up) merged with the manual line.
pub(crate) struct WithManual {
    os: Option<Box<dyn NetEvents>>,
    manual: UnboundedReceiver<NetEvent>,
}

impl WithManual {
    pub(crate) fn new(os: Option<Box<dyn NetEvents>>, manual: UnboundedReceiver<NetEvent>) -> Self {
        Self { os, manual }
    }

    async fn next_event(&mut self) -> Option<NetEvent> {
        let Some(os) = self.os.as_mut() else {
            return self.manual.recv().await;
        };
        tokio::select! {
            e = os.next() => e,
            e = self.manual.recv() => e,
        }
    }
}

impl NetEvents for WithManual {
    fn next(&mut self) -> BoxFuture<'_, Option<NetEvent>> {
        Box::pin(self.next_event())
    }
}
