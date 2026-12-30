//! The shared dial of the pool (`pool_dial.rs`) on a paused clock: it goes on after a request gives up, all
//! requests get its result, and it ends with the pool. The client transport is a wrapper with a slow `connect`.

use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::time::sleep;

use super::*;
use crate::exit::test_support::Scripted;
use crate::exit::{PeerConnPool, EXIT_CODE_OK, EXIT_PROTOCOL_VERSION};
use crate::transport::net::facade::test_support::{pid, secret, Spy};
use crate::transport::net::mem::MemNet;
use crate::transport::net::service::EXIT;
use crate::transport::net::{
    BoxFuture, NetError, NetInfo, NetResult, NetStackBuilder, PeerAddr, RelayRef, StreamPair,
    Transport,
};

/// How long one `connect` takes: longer than a request that gives up, shorter than the dial limit.
const DIAL_TAKES: Duration = Duration::from_secs(13);
/// After this time a request of the tests gives up.
const GIVE_UP: Duration = Duration::from_secs(10);

#[tokio::test(start_paused = true)]
async fn dial_goes_on_after_the_request_gives_up() {
    // given
    let fx = setup(Outcome::Open);
    assert!(fx.request_that_gives_up().await, "the request gave up");

    // when
    sleep(Duration::from_secs(4)).await;

    // then: the dial ran to its end, and the next request uses its connection
    assert_eq!(fx.counts.returned(), 1);
    assert!(fx.request().await.is_ok());
    assert_eq!(fx.counts.calls(), 1);
}

#[tokio::test(start_paused = true)]
async fn failed_dial_ends_after_the_request_gave_up() {
    // given
    let fx = setup(Outcome::Fail);
    assert!(fx.request_that_gives_up().await, "the request gave up");

    // when
    sleep(Duration::from_secs(4)).await;

    // then: the transport returned its error itself, and the next request dials again
    assert_eq!(fx.counts.returned(), 1);
    assert!(fx.request().await.is_err());
    assert_eq!(fx.counts.calls(), 2);
}

#[tokio::test(start_paused = true)]
async fn waiting_requests_share_one_dial() {
    // given
    let fx = setup(Outcome::Fail);

    // when
    let (a, b, c) = tokio::join!(fx.request(), fx.request(), fx.request());

    // then
    let texts: Vec<String> = [a, b, c]
        .map(|res| format!("{:#}", res.err().expect("the dial failed")))
        .into();
    assert_eq!(fx.counts.calls(), 1);
    assert!(texts[0].contains("refused by the test"), "{}", texts[0]);
    assert_eq!(texts[0], texts[1]);
    assert_eq!(texts[0], texts[2]);
}

#[tokio::test(start_paused = true)]
async fn dropped_pool_ends_the_dial() {
    // given: a dial that still runs
    let fx = setup(Outcome::Open);
    assert!(fx.request_that_gives_up().await, "the request gave up");
    assert_eq!(fx.counts.dropped(), 0);

    // when
    let Fx { pool, counts, .. } = fx;
    drop(pool);
    sleep(Duration::from_secs(1)).await;

    // then: `connect` was dropped before it returned
    assert_eq!(counts.dropped(), 1);
    assert_eq!(counts.returned(), 0);
}

#[tokio::test(start_paused = true)]
async fn dial_that_panics_gives_an_error() {
    // given
    let fx = setup(Outcome::Panic);

    // when
    let res = fx.request().await;

    // then: an error, and the next request dials again
    let text = format!("{:#}", res.err().expect("the dial failed"));
    assert!(text.contains("didn't open"), "{text}");
    assert!(fx.request().await.is_err());
    assert_eq!(fx.counts.calls(), 2);
}

/// What `connect` does after `DIAL_TAKES`.
#[derive(Clone, Copy)]
enum Outcome {
    Open,
    Fail,
    Panic,
}

/// What happened to the calls of `connect`.
#[derive(Default)]
struct Counts {
    calls: AtomicUsize,
    returned: AtomicUsize,
    dropped: AtomicUsize,
}

impl Counts {
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn returned(&self) -> usize {
        self.returned.load(Ordering::SeqCst)
    }

    /// Calls whose future is gone, returned or not.
    fn dropped(&self) -> usize {
        self.dropped.load(Ordering::SeqCst)
    }
}

/// Counts the drop of one `connect` future.
struct Alive(Arc<Counts>);

impl Drop for Alive {
    fn drop(&mut self) {
        self.0.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

struct Fx {
    client: NetStack,
    _server: NetStack,
    pool: PeerConnPool,
    counts: Arc<Counts>,
}

impl Fx {
    async fn request(&self) -> Result<StreamPair> {
        self.pool.open_peer_stream(&self.client, pid(2)).await
    }

    /// Whether a request cut after `GIVE_UP` was still waiting.
    async fn request_that_gives_up(&self) -> bool {
        timeout(GIVE_UP, self.request()).await.is_err()
    }
}

fn setup(outcome: Outcome) -> Fx {
    let net = MemNet::new();
    let server = NetStackBuilder::new(secret(2))
        .transport(Spy::on(&net, &secret(2)).shared())
        .serve(
            EXIT,
            Arc::new(Scripted::new(&[EXIT_PROTOCOL_VERSION, EXIT_CODE_OK])),
        )
        .build()
        .expect("exit built");
    let counts = Arc::new(Counts::default());
    let transport = Arc::new(Slow {
        inner: Spy::on(&net, &secret(1)).shared(),
        outcome,
        counts: counts.clone(),
    });
    let client = NetStackBuilder::new(secret(1))
        .transport(transport)
        .build()
        .expect("client built");
    client.add_hints(server.invite_addrs()[0].clone());
    Fx {
        client,
        _server: server,
        pool: PeerConnPool::default(),
        counts,
    }
}

/// A wrapper transport with a slow `connect`; the rest is delegated.
struct Slow {
    inner: Arc<dyn Transport>,
    outcome: Outcome,
    counts: Arc<Counts>,
}

impl Transport for Slow {
    fn kind(&self) -> &'static str {
        self.inner.kind()
    }
    fn me(&self) -> PeerId {
        self.inner.me()
    }
    fn local_addr(&self) -> PeerAddr {
        self.inner.local_addr()
    }
    fn can_reach(&self, to: &PeerAddr) -> bool {
        self.inner.can_reach(to)
    }
    fn add_hints(&self, addr: &PeerAddr) {
        self.inner.add_hints(addr)
    }
    fn set_relays(&self, relays: &[RelayRef]) {
        self.inner.set_relays(relays)
    }
    fn serve(&self, svcs: &[ServiceId]) {
        self.inner.serve(svcs)
    }
    fn connect(
        &self,
        to: &PeerAddr,
        svc: ServiceId,
    ) -> BoxFuture<'_, NetResult<Arc<dyn PeerConn>>> {
        let (outcome, counts) = (self.outcome, self.counts.clone());
        counts.calls.fetch_add(1, Ordering::SeqCst);
        let open = self.inner.connect(to, svc);
        Box::pin(async move {
            let _alive = Alive(counts.clone());
            sleep(DIAL_TAKES).await;
            let out = match outcome {
                Outcome::Open => open.await,
                Outcome::Fail => Err(NetError::Other(anyhow!("refused by the test"))),
                Outcome::Panic => panic!("the dial panics, as the test asks"),
            };
            counts.returned.fetch_add(1, Ordering::SeqCst);
            out
        })
    }
    fn accept(&self) -> BoxFuture<'_, Option<(ServiceId, Arc<dyn PeerConn>)>> {
        self.inner.accept()
    }
    fn net_info(&self) -> NetInfo {
        self.inner.net_info()
    }
    fn close(&self) -> BoxFuture<'_, ()> {
        self.inner.close()
    }
}
