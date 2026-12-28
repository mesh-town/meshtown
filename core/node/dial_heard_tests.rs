//! Tests of dialing a member whose `hello` arrived through another member (`PeerDialer::on_heard`): a `mem`
//! stack with no traffic, only the decision to make the waiting retry due.

use std::collections::BTreeSet;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::members::access::tally::Ledger;
use crate::members::access::view::Verdicts;
use crate::members::membership::{MemberEvent, Members};
use crate::node::output::log_page;
use crate::node::start::transports_mem::KeyedMem;
use crate::transport::net::contract::{must_finish, pid, SEED_A, SEED_B};
use crate::transport::net::mem::MemNet;
use crate::transport::net::{NetStackBuilder, NodeSecret, Transport};
use crate::transport::transfer_probe::ProbeSettings;
use portable_atomic::AtomicU64;
use tokio::sync::watch;

#[tokio::test]
async fn heard_member_not_connected_is_dialed() {
    let mut fx = setup();
    fx.when_heard_b();
    assert!(fx.is_due(), "the retry must be due now");
    fx.close().await;
}

#[tokio::test]
async fn heard_connected_member_is_not_dialed() {
    let mut fx = setup();
    fx.members.add_verified_conn(pid(SEED_B));
    fx.when_heard_b();
    assert!(!fx.is_due(), "B is already a member");
    fx.close().await;
}

#[tokio::test]
async fn heard_denied_member_is_not_dialed() {
    let mut fx = setup();
    fx.members.access().publish(Verdicts {
        me: pid(SEED_A),
        ledger: Arc::new(Ledger::empty()),
        blocks: BTreeSet::from([pid(SEED_B)]),
    });
    fx.when_heard_b();
    assert!(!fx.is_due(), "access denies B");
    fx.close().await;
}

#[tokio::test]
async fn closed_stack_does_nothing() {
    let mut fx = setup();
    must_finish(fx.stack.clone().close()).await;
    fx.when_heard_b();
    assert!(!fx.is_due(), "the stack is closed");
}

#[tokio::test]
async fn failure_of_a_heard_dial_is_in_the_log() {
    // given: B failed five times, so its sixth attempt is quiet
    let mut fx = setup();
    for _ in 0..5 {
        fx.fail_b("earlier dial");
    }

    // when: a hello arrives and its dial fails, then an ordinary dial fails
    fx.when_heard_b();
    fx.dialer.dial_due_peers();
    fx.fail_b("dial after a hello");
    fx.fail_b("later dial");

    // then: only the dial after the hello is in the log
    let log: Vec<String> = log_page(0, 2000)
        .lines
        .into_iter()
        .map(|l| l.text)
        .collect();
    let told = |reason: &str| log.iter().any(|l| l.starts_with(reason));
    assert!(told("dial after a hello; attempt 6"), "{log:?}");
    assert!(!told("later dial"), "{log:?}");
    fx.close().await;
}

struct Fixture {
    dialer: PeerDialer,
    stack: NetStack,
    members: Members,
    /// The receivers keep the channels open.
    _events_rx: mpsc::UnboundedReceiver<MemberEvent>,
    _failed_rx: mpsc::UnboundedReceiver<DialFailed>,
}

/// The `PeerDialer` of node A with a retry of B that waits out its first pause.
fn setup() -> Fixture {
    let net = MemNet::new();
    let secret_a = NodeSecret::from_bytes(&[SEED_A; 32]);
    let a: Arc<dyn Transport> = KeyedMem::new(&net, &secret_a);
    let stack = NetStackBuilder::new(secret_a)
        .transport(a)
        .build()
        .expect("stack built");
    let (events, events_rx) = mpsc::unbounded_channel();
    let ctx = member_context(events);
    let members = ctx.members.clone();
    let (failed_tx, failed_rx) = mpsc::unbounded_channel();
    let mut dialer = PeerDialer::new(pid(SEED_A), stack.clone(), ctx, failed_tx);
    dialer.on_peer_down(pid(SEED_B), "code 4294901762: no frames for too long");
    Fixture {
        dialer,
        stack,
        members,
        _events_rx: events_rx,
        _failed_rx: failed_rx,
    }
}

fn member_context(events: mpsc::UnboundedSender<MemberEvent>) -> MemberContext {
    let probe = ProbeSettings {
        first_delay: Duration::from_secs(3600),
        interval_secs: Arc::new(AtomicU64::new(3600)),
        ok_probe_count: Arc::new(AtomicUsize::new(0)),
        exits: watch::channel(Default::default()).1,
        full_cycle: false,
    };
    MemberContext {
        own_id: pid(SEED_A),
        handshake_key: [7; 32],
        members: Members::default(),
        events,
        probe,
        own_name_tx: watch::channel("A".to_string()).0,
    }
}

impl Fixture {
    fn when_heard_b(&mut self) {
        self.dialer.on_heard(&short_peer_id(&pid(SEED_B)));
    }

    fn is_due(&self) -> bool {
        self.dialer
            .next_redial_at()
            .is_some_and(|at| at <= Instant::now())
    }

    fn fail_b(&mut self, reason: &str) {
        self.dialer.on_dial_failed(DialFailed {
            peer: pid(SEED_B),
            reason: reason.to_string(),
            refusal: DialRefusal::NotRefused,
            answered: false,
        });
    }

    async fn close(self) {
        must_finish(self.stack.close()).await;
    }
}
