//! The dial limit of the node: a `connect` that never finishes fails at `DIAL_LIMIT`, and the text names it.
//! The clock is paused.

use std::sync::atomic::AtomicUsize;
use std::sync::Arc;

use portable_atomic::AtomicU64;
use tokio::sync::watch;
use tokio::time::Instant;

use super::*;
use crate::members::membership::Members;
use crate::transport::net::facade::test_support::{pid, secret};
use crate::transport::net::{
    BoxFuture, NetInfo, NetResult, NetStackBuilder, PeerConn, PeerId, RelayRef, ServiceId,
    Transport,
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
        exits: watch::channel(Vec::new()).1,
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
    let reason = failures.try_recv().expect("a failure").reason;
    assert!(
        reason.ends_with("didn't finish within 28 s"),
        "got: {reason}"
    );
    let limit = Duration::from_secs(28);
    assert!(
        took >= limit && took < limit + Duration::from_millis(100),
        "took {took:?}"
    );
}
