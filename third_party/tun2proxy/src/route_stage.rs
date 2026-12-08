//! The route lookup stage: the router answers off the accept loop, so a slow lookup never stalls the loop.

use crate::router::{Proto, SessionRouter};
use ipstack::IpStackStream;
use socks5_impl::UserKey;
use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{
    Semaphore,
    mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
};

/// Lookups that run at the same time; more wait in their own tasks, not in the accept loop.
const MAX_LOOKUPS: usize = 64;

/// A stream with the answer of the router, ready for the accept loop.
pub(crate) struct Routed {
    pub stream: IpStackStream,
    pub key: Option<UserKey>,
    accepted: Instant,
}

pub(crate) struct RouteStage {
    router: Arc<dyn SessionRouter>,
    permits: Arc<Semaphore>,
    tx: UnboundedSender<Routed>,
    rx: UnboundedReceiver<Routed>,
}

impl RouteStage {
    pub(crate) fn new(router: Arc<dyn SessionRouter>) -> Self {
        let (tx, rx) = unbounded_channel();
        Self {
            router,
            permits: Arc::new(Semaphore::new(MAX_LOOKUPS)),
            tx,
            rx,
        }
    }

    /// Starts the lookup for a new stream. The answer comes back through [`RouteStage::next`].
    pub(crate) fn submit(&self, stream: IpStackStream) {
        let accepted = Instant::now();
        let Some((src, proto)) = source_of(&stream) else {
            let _ = self.tx.send(Routed {
                stream,
                key: None,
                accepted,
            });
            return;
        };
        let (router, permits, tx) = (self.router.clone(), self.permits.clone(), self.tx.clone());
        #[allow(clippy::disallowed_methods)] // a lookup task ends with its answer
        tokio::spawn(async move {
            let _permit = permits.acquire_owned().await;
            let Some(key) = lookup(router, src, proto).await else {
                return; // the stream is dropped here: the session closes
            };
            let _ = tx.send(Routed { stream, key, accepted });
        });
    }

    /// The next stream with its answer; waits for ever when no lookup runs.
    pub(crate) async fn next(&mut self) -> Option<Routed> {
        let routed = self.rx.recv().await?;
        log::debug!("route wait for {} ms", routed.accepted.elapsed().as_millis());
        Some(routed)
    }
}

fn source_of(stream: &IpStackStream) -> Option<(SocketAddr, Proto)> {
    match stream {
        IpStackStream::Tcp(tcp) => Some((tcp.local_addr(), Proto::Tcp)),
        IpStackStream::Udp(udp) => Some((udp.local_addr(), Proto::Udp)),
        _ => None,
    }
}

/// `None`: the lookup failed. `Some(answer)`: the router answered.
async fn lookup(router: Arc<dyn SessionRouter>, src: SocketAddr, proto: Proto) -> Option<Option<UserKey>> {
    let started = Instant::now();
    let answer = tokio::task::spawn_blocking(move || router.credentials(src, proto)).await;
    let took: Duration = started.elapsed();
    log::debug!("route lookup for {src} took {} ms", took.as_millis());
    answer.inspect_err(|err| log::warn!("route lookup for {src} failed: {err}")).ok()
}
