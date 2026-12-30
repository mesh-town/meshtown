//! The dial limit of the node: a `connect` that never finishes fails at `DIAL_LIMIT`, and the text names it.
//! The clock is paused.

use std::sync::atomic::AtomicUsize;
use std::sync::Arc;

use portable_atomic::AtomicU64;
use tokio::sync::watch;
use tokio::time::Instant;

use super::*;
use crate::members::access::view::Deny;
use crate::members::membership::Members;
use crate::transport::net::facade::test_support::{pid, secret};
use crate::transport::net::{
    BoxFuture, LinkInfo, NetError, NetInfo, NetResult, NetStackBuilder, PeerConn, PeerId, RelayRef,
    ServiceId, StreamPair, Transport,
};
use crate::transport::transfer_probe::ProbeSettings;

/// A transport whose `connect` and `accept` never finish.
struct Hanging(PeerId);

impl Transport for Hanging {
    fn kind(&self) -> &'static str {
        "hanging"
    }
    fn me(&self) -> PeerId {
        self.0
    }
    fn local_addr(&self) -> PeerAddr {
        PeerAddr::new(self.0)
    }
    fn can_reach(&self, _to: &PeerAddr) -> bool {
        true
    }
    fn add_hints(&self, _addr: &PeerAddr) {}
    fn set_relays(&self, _relays: &[RelayRef]) {}
    fn serve(&self, _svcs: &[ServiceId]) {}
    fn connect(
        &self,
        _to: &PeerAddr,
        _svc: ServiceId,
    ) -> BoxFuture<'_, NetResult<Arc<dyn PeerConn>>> {
        Box::pin(std::future::pending())
    }
    fn accept(&self) -> BoxFuture<'_, Option<(ServiceId, Arc<dyn PeerConn>)>> {
        Box::pin(std::future::pending())
    }
    fn net_info(&self) -> NetInfo {
        NetInfo::default()
    }
    fn close(&self) -> BoxFuture<'_, ()> {
        Box::pin(async {})
    }
}

fn member_context() -> MemberContext {
    let probe = ProbeSettings {
        first_delay: Duration::from_secs(3600),
        interval_secs: Arc::new(AtomicU64::new(3600)),
        ok_probe_count: Arc::new(AtomicUsize::new(0)),
        exits: watch::channel(Default::default()).1,
        full_cycle: false,
    };
    MemberContext {
        own_id: pid(1),
        handshake_key: [7; 32],
        members: Members::default(),
        events: mpsc::unbounded_channel().0,
        probe,
        own_name_tx: watch::channel("A".to_string()).0,
    }
}

#[tokio::test(start_paused = true)]
async fn hanging_connect_fails_at_the_dial_limit() {
    // given
    let stack = NetStackBuilder::new(secret(1))
        .transport(Arc::new(Hanging(pid(1))))
        .build()
        .expect("stack built");
    let (failed, mut failures) = mpsc::unbounded_channel();
    let started = Instant::now();
    // when
    dial_peer(stack, PeerAddr::new(pid(2)), member_context(), 1, failed).await;
    // then
    let took = started.elapsed();
    let failure = failures.try_recv().expect("a failure");
    assert!(!failure.answered, "a dial cut at the limit");
    let reason = failure.reason;
    assert!(
        reason.ends_with("didn't finish within 45 s"),
        "got: {reason}"
    );
    let limit = Duration::from_secs(45);
    assert!(
        took >= limit && took < limit + Duration::from_millis(100),
        "took {took:?}"
    );
}

/// What `connect` of `Failing` gives.
#[derive(Clone, Copy)]
enum Gives {
    /// An error: the member answered, or not.
    Error { answered: bool },
    /// A connection on which no stream opens. With `refused`, the other side has closed it with a refusal.
    Conn { refused: bool },
}

/// A transport whose dial or handshake fails.
struct Failing {
    me: PeerId,
    gives: Gives,
}

/// A connection for the handshake that cannot succeed.
struct Broken {
    peer: PeerId,
    refused: bool,
}

impl PeerConn for Broken {
    fn peer(&self) -> PeerId {
        self.peer
    }
    fn stable_id(&self) -> u64 {
        1
    }
    fn open(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        match self.refused {
            true => Box::pin(async { Err(NetError::Closed) }),
            false => Box::pin(std::future::pending()),
        }
    }
    fn accept(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        Box::pin(std::future::pending())
    }
    fn link(&self) -> LinkInfo {
        LinkInfo::default()
    }
    fn close(&self, _code: u32, _reason: &[u8]) {}
    fn closed(&self) -> BoxFuture<'_, ()> {
        Box::pin(async {})
    }
    fn close_reason(&self) -> String {
        match self.refused {
            true => "code 403: excluded".to_string(),
            false => String::new(),
        }
    }
}

impl Transport for Failing {
    fn kind(&self) -> &'static str {
        "failing"
    }
    fn me(&self) -> PeerId {
        self.me
    }
    fn local_addr(&self) -> PeerAddr {
        PeerAddr::new(self.me)
    }
    fn can_reach(&self, _to: &PeerAddr) -> bool {
        true
    }
    fn add_hints(&self, _addr: &PeerAddr) {}
    fn set_relays(&self, _relays: &[RelayRef]) {}
    fn serve(&self, _svcs: &[ServiceId]) {}
    fn connect(
        &self,
        _to: &PeerAddr,
        _svc: ServiceId,
    ) -> BoxFuture<'_, NetResult<Arc<dyn PeerConn>>> {
        let text = "no path".to_string();
        let out: NetResult<Arc<dyn PeerConn>> = match self.gives {
            Gives::Error { answered: true } => Err(NetError::answered(text)),
            Gives::Error { answered: false } => Err(NetError::Other(anyhow::anyhow!(text))),
            Gives::Conn { refused } => {
                let peer = pid(2);
                Ok(Arc::new(Broken { peer, refused }))
            }
        };
        Box::pin(async move { out })
    }
    fn accept(&self) -> BoxFuture<'_, Option<(ServiceId, Arc<dyn PeerConn>)>> {
        Box::pin(std::future::pending())
    }
    fn net_info(&self) -> NetInfo {
        NetInfo::default()
    }
    fn close(&self) -> BoxFuture<'_, ()> {
        Box::pin(async {})
    }
}

/// The failure of one dial of `pid(2)` over `Failing`.
async fn failure_of(gives: Gives) -> DialFailed {
    let transport = Failing { me: pid(1), gives };
    let stack = NetStackBuilder::new(secret(1))
        .transport(Arc::new(transport))
        .build()
        .expect("stack built");
    let (failed, mut failures) = mpsc::unbounded_channel();
    dial_peer(stack, PeerAddr::new(pid(2)), member_context(), 1, failed).await;
    failures.try_recv().expect("a failure")
}

#[tokio::test]
async fn connect_failure_carries_the_answer_of_the_member() {
    for answered in [true, false] {
        // when
        let failure = failure_of(Gives::Error { answered }).await;
        // then: the text is the same in both cases
        assert_eq!(failure.answered, answered);
        let text = format!("no connection to {}: no path", short_peer_id(&pid(2)));
        assert_eq!(failure.reason, text);
    }
}

#[tokio::test(start_paused = true)]
async fn broken_handshake_counts_as_an_answer() {
    // the other side stays silent
    let silent = failure_of(Gives::Conn { refused: false }).await;
    assert_eq!(silent.refusal, DialRefusal::NotRefused, "{}", silent.reason);
    assert!(silent.answered, "{}", silent.reason);

    // the other side refuses us
    let refused = failure_of(Gives::Conn { refused: true }).await;
    let refusal = DialRefusal::ByPeer(Deny::Excluded);
    assert_eq!(refused.refusal, refusal, "{}", refused.reason);
    assert!(!refused.answered, "{}", refused.reason);
}
