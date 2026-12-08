//! The route lookup stage: the router answers off the accept loop, so a slow lookup never stalls the loop.

use crate::router::{Proto, SessionRouter};
use ipstack::IpStackStream;
use socks5_impl::UserKey;
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{
    Semaphore,
    mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    oneshot::{self, error::TryRecvError},
};

/// Lookups that run at the same time; more wait in their own tasks, not in the accept loop.
const MAX_LOOKUPS: usize = 64;

/// Sources with a stream on the way; above this the table drops the entries that have ended.
const MAX_CHAINS: usize = 4096;

/// The end of the last stream of a source that is on its way to the loop.
type Chains = HashMap<(SocketAddr, Proto), oneshot::Receiver<()>>;

/// A stream with the answer of the router, ready for the accept loop.
pub(crate) struct Routed {
    pub stream: IpStackStream,
    pub key: Option<UserKey>,
    accepted: Instant,
}

pub(crate) struct RouteStage {
    router: Arc<dyn SessionRouter>,
    permits: Arc<Semaphore>,
    chains: Chains,
    tx: UnboundedSender<Routed>,
    rx: UnboundedReceiver<Routed>,
}

impl RouteStage {
    pub(crate) fn new(router: Arc<dyn SessionRouter>) -> Self {
        let (tx, rx) = unbounded_channel();
        Self {
            router,
            permits: Arc::new(Semaphore::new(MAX_LOOKUPS)),
            chains: Chains::new(),
            tx,
            rx,
        }
    }

    /// Starts the lookup for a new stream. The answer comes back through [`RouteStage::next`].
    pub(crate) fn submit(&mut self, stream: IpStackStream) {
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
        let (ended, behind) = oneshot::channel();
        let before = self.chain(src, proto, behind);
        #[allow(clippy::disallowed_methods)] // a lookup task ends with its answer
        tokio::spawn(async move {
            let _ended = ended; // dropped with the task: the next stream of this source may go
            let permit = permits.acquire_owned().await;
            if tx.is_closed() {
                return; // the loop has ended: no use to look up
            }
            let found = lookup(router, src, proto).await;
            drop(permit);
            let Some(key) = found else {
                return; // the stream is dropped here: the session closes
            };
            if let Some(before) = before {
                let _ = before.await; // streams of one source reach the loop in the order they came
            }
            let _ = tx.send(Routed { stream, key, accepted });
        });
    }

    /// Puts `behind` in the place of the last stream of this source; returns that stream's end.
    fn chain(&mut self, src: SocketAddr, proto: Proto, behind: oneshot::Receiver<()>) -> Option<oneshot::Receiver<()>> {
        if self.chains.len() >= MAX_CHAINS {
            self.chains.retain(|_, end| matches!(end.try_recv(), Err(TryRecvError::Empty)));
        }
        self.chains.insert((src, proto), behind)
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
