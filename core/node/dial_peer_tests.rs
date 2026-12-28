//! Tests of dialing through `NetStack` (`node/dial.rs`): `PeerDialer` over the `mem` transport (dial by key). The state of pauses is in
//! `redial_tests.rs`; here only the decision "whether to start a dial" and the failure text.

use super::*;
use crate::members::access::tally::Ledger;
use crate::members::access::view::Verdicts;
use crate::members::membership::{MemberContext, MemberEvent, Members};
use crate::node::start::transports_mem::KeyedMem;
use crate::transport::net::contract::{must_finish, must_finish_within, pid, SEED_A, SEED_B};
use crate::transport::net::mem::MemNet;
use crate::transport::net::PeerAddr;
use crate::transport::net::{NetStack, NetStackBuilder, NodeSecret, Transport, AUTH};
use crate::transport::transfer_probe::ProbeSettings;
use portable_atomic::AtomicU64;
use std::collections::BTreeSet;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, watch};

/// How long to wait to see whether a wrong dial or failure shows up that shouldn't.
const QUIET: Duration = Duration::from_millis(300);
/// Time limit for a failure or for the peer to accept the dial.
const FAILURE_LIMIT: Duration = Duration::from_secs(20);

mod transport_closed {
    use super::*;

    #[tokio::test]
    async fn closed_stack_no_redial() {
        // given: node A's stack is closed (stop or network switch)
        let mut fx = setup(Opts {
            transport_closed: true,
        })
        .await;
        // when: member B's address is found
        fx.when_found_b();
        // then: no dial started, no failure came to the channel
        fx.then_no_dial_and_no_failure().await;
    }
}

mod key_only_address {
    use super::*;

    #[tokio::test]
    async fn found_without_hints_dials() {
        // given: peer B is alive in the mem network and accepts; the address has only a key
        let mut fx = setup(Opts::default()).await;
        // when: B's address is found without hints
        fx.when_found_b_key_only();
        // then: B received an incoming connection
        let got = must_finish_within(FAILURE_LIMIT, fx.peer_b.accept()).await;
        assert!(got.is_some(), "the dial by key didn't reach B");
        fx.close().await;
    }
}

mod unreachable_address {
    use super::*;

    #[tokio::test]
    async fn found_unreachable_skipped() {
        // given: B is not in the network (the slot is closed)
        let mut fx = setup(Opts::default()).await;
        fx.peer_b.close().await;
        // when: B's address is found
        fx.when_found_b_key_only();
        // then: no dial and no failure
        fx.then_no_dial_and_no_failure().await;
        fx.close().await;
    }
}

mod down_reason {
    use super::*;

    #[tokio::test]
    async fn down_for_net_change_redials_without_pause() {
        let mut fx = setup(Opts::default()).await;
        fx.dialer.on_peer_down(
            pid(SEED_B),
            &format!("code 4294901763: {}", crate::transport::net::NET_CHANGED),
        );
        let due = fx.dialer.next_redial_at().expect("attempt scheduled");
        assert!(
            due <= Instant::now(),
            "after a network change the retry has no pause"
        );
        fx.close().await;
    }

    #[tokio::test]
    async fn down_for_silence_keeps_first_step() {
        let mut fx = setup(Opts::default()).await;
        fx.dialer
            .on_peer_down(pid(SEED_B), "code 4294901762: no frames for too long");
        let due = fx.dialer.next_redial_at().expect("attempt scheduled");
        assert!(
            due > Instant::now() + Duration::from_secs(1),
            "silence - the usual first pause"
        );
        fx.close().await;
    }
}

mod refused_by_us {
    use super::*;

    #[tokio::test]
    async fn own_refusal_with_access_open_redials_at_once() {
        // given: our list lets B in (the default list is open), so a refusal by it is a stale verdict
        let mut fx = setup(Opts::default()).await;

        // when: a dial of B fails because our own list refused it
        fx.dialer.on_dial_failed(DialFailed {
            peer: pid(SEED_B),
            reason: "refused".into(),
            refusal: DialRefusal::ByUs(Deny::Excluded),
            answered: false,
        });

        // then: the retry is due at once, not after the first step of the pause ladder
        let due = fx.dialer.next_redial_at().expect("attempt scheduled");
        assert!(
            due <= Instant::now() + Duration::from_secs(1),
            "the retry must not wait for the ladder"
        );
        fx.close().await;
    }

    #[tokio::test]
    async fn own_refusal_with_access_closed_waits_without_a_retry() {
        // given: our list denies B (blocked), so the refusal is current
        let mut fx = setup(Opts::default()).await;
        fx.members.access().publish(Verdicts {
            me: pid(SEED_A),
            ledger: Arc::new(Ledger::empty()),
            blocks: BTreeSet::from([pid(SEED_B)]),
        });

        // when: a dial of B fails because our own list refused it
        fx.dialer.on_dial_failed(DialFailed {
            peer: pid(SEED_B),
            reason: "refused".into(),
            refusal: DialRefusal::ByUs(Deny::Blocked),
            answered: false,
        });

        // then: no retry is scheduled; the dial waits until access lets B in
        assert!(
            fx.dialer.next_redial_at().is_none(),
            "no retry while B is denied"
        );
        fx.close().await;
    }
}

mod incoming_failed {
    use super::*;

    /// A retry of B waits out a first pause.
    async fn waiting_fixture() -> Fixture {
        let mut fx = setup(Opts::default()).await;
        fx.dialer
            .on_peer_down(pid(SEED_B), "code 4294901762: no frames for too long");
        fx
    }

    fn is_due(fx: &Fixture) -> bool {
        fx.dialer
            .next_redial_at()
            .is_some_and(|at| at <= Instant::now())
    }

    #[tokio::test]
    async fn wakes_a_waiting_peer() {
        let mut fx = waiting_fixture().await;
        assert!(!is_due(&fx));
        fx.dialer.on_incoming_failed(pid(SEED_B));
        assert!(is_due(&fx), "the retry must be due now");
        fx.close().await;
    }

    #[tokio::test]
    async fn denied_peer_is_not_dialed() {
        let mut fx = waiting_fixture().await;
        fx.members.access().publish(Verdicts {
            me: pid(SEED_A),
            ledger: Arc::new(Ledger::empty()),
            blocks: BTreeSet::from([pid(SEED_B)]),
        });
        fx.dialer.on_incoming_failed(pid(SEED_B));
        assert!(!is_due(&fx), "access denies B");
        fx.close().await;
    }

    #[tokio::test]
    async fn closed_stack_is_not_redialed() {
        let mut fx = waiting_fixture().await;
        must_finish(fx.stack.clone().close()).await;
        fx.dialer.on_incoming_failed(pid(SEED_B));
        assert!(!is_due(&fx), "the stack is closed");
    }

    #[tokio::test]
    async fn live_session_is_not_redialed() {
        let mut fx = waiting_fixture().await;
        fx.members.add_verified_conn(pid(SEED_B));
        fx.dialer.on_incoming_failed(pid(SEED_B));
        assert!(!is_due(&fx), "B is already a member");
        fx.close().await;
    }

    #[tokio::test(start_paused = true)]
    async fn up_event_resets_the_counter_series() {
        // given: B's counter-dial series is used up through the dialer
        let mut fx = waiting_fixture().await;
        for _ in 0..4 {
            fx.dialer.redial.started(pid(SEED_B));
            fx.dialer.redial.failed(
                pid(SEED_B),
                Instant::now(),
                0,
                crate::node::redial::Failure::Silent,
            );
        }
        for _ in 0..crate::node::redial::COUNTER_BURST {
            tokio::time::advance(Duration::from_secs(6)).await;
            fx.dialer.on_incoming_failed(pid(SEED_B));
            assert!(is_due(&fx), "the counter-dial is allowed");
            fx.dialer.redial.started(pid(SEED_B));
            fx.dialer.redial.failed(
                pid(SEED_B),
                Instant::now(),
                0,
                crate::node::redial::Failure::Silent,
            );
        }
        tokio::time::advance(Duration::from_secs(6)).await;
        fx.dialer.on_incoming_failed(pid(SEED_B));
        assert!(!is_due(&fx), "the series is used up");

        // when: B is confirmed, then fails again
        fx.dialer.on_peer_up(pid(SEED_B));
        fx.dialer.redial.started(pid(SEED_B));
        fx.dialer.redial.failed(
            pid(SEED_B),
            Instant::now(),
            0,
            crate::node::redial::Failure::Silent,
        );
        tokio::time::advance(Duration::from_secs(1)).await;
        fx.dialer.on_incoming_failed(pid(SEED_B));

        // then: the peer is due now again
        assert!(is_due(&fx), "the series restarted after Up");
        fx.close().await;
    }
}

mod answered {
    use super::*;
    use crate::node::redial::{REDIAL_CAP, REDIAL_LONG};

    /// The id of a neighbor that is linked but never dialed.
    const NEIGHBOR: u8 = 9;

    /// Five failed dials of B; `answered` — the member answered each time.
    fn fail_five_times(fx: &mut Fixture, answered: bool) {
        for _ in 0..5 {
            fx.dialer.on_dial_failed(DialFailed {
                peer: pid(SEED_B),
                reason: "no path".into(),
                refusal: DialRefusal::NotRefused,
                answered,
            });
        }
    }

    fn wait_of_b(fx: &Fixture) -> Duration {
        let due = fx.dialer.redial.due_of(pid(SEED_B)).expect("B waits");
        due.saturating_duration_since(Instant::now())
    }

    #[tokio::test(start_paused = true)]
    async fn no_neighbor_keeps_the_pause_on_the_ladder() {
        let mut fx = setup(Opts::default()).await;
        fail_five_times(&mut fx, true);
        let wait = wait_of_b(&fx);
        assert!(wait >= REDIAL_CAP && wait <= REDIAL_CAP * 5 / 4, "{wait:?}");
        fx.close().await;
    }

    #[tokio::test(start_paused = true)]
    async fn one_neighbor_gets_the_long_pause() {
        let mut fx = setup(Opts::default()).await;
        fx.members.add_verified_conn(pid(NEIGHBOR));
        fail_five_times(&mut fx, true);
        assert!(wait_of_b(&fx) >= REDIAL_LONG);
        fx.close().await;
    }

    #[tokio::test(start_paused = true)]
    async fn one_silent_dial_after_answers_keeps_the_ladder() {
        let mut fx = setup(Opts::default()).await;
        fail_five_times(&mut fx, true);
        fx.dialer.on_dial_failed(DialFailed {
            peer: pid(SEED_B),
            reason: "silent".into(),
            refusal: DialRefusal::NotRefused,
            answered: false,
        });
        assert!(wait_of_b(&fx) <= REDIAL_CAP * 5 / 4);
        fx.close().await;
    }

    #[tokio::test(start_paused = true)]
    async fn silent_member_alone_gets_the_long_pause() {
        let mut fx = setup(Opts::default()).await;
        fail_five_times(&mut fx, false);
        assert!(wait_of_b(&fx) >= REDIAL_LONG);
        fx.close().await;
    }

    #[tokio::test(start_paused = true)]
    async fn losing_the_last_neighbor_shortens_the_wait() {
        // given: B waits out a long pause while two neighbors are linked
        let mut fx = setup(Opts::default()).await;
        fx.members.add_verified_conn(pid(NEIGHBOR));
        fx.members.add_verified_conn(pid(NEIGHBOR + 1));
        fail_five_times(&mut fx, true);

        // when: one neighbor goes down, then the last one
        fx.members.remove_verified_conn(pid(NEIGHBOR));
        fx.dialer.on_peer_down(pid(NEIGHBOR), "gone");
        assert!(wait_of_b(&fx) >= REDIAL_LONG, "a neighbor is still linked");
        fx.members.remove_verified_conn(pid(NEIGHBOR + 1));
        fx.dialer.on_peer_down(pid(NEIGHBOR + 1), "gone");

        // then
        assert_eq!(wait_of_b(&fx), REDIAL_CAP);
        fx.close().await;
    }
}

// ---- helpers ----

#[derive(Default)]
struct Opts {
    /// Closes the stack before `on_addr_found`.
    transport_closed: bool,
}

struct Fixture {
    dialer: PeerDialer,
    stack: NetStack,
    /// Peer B's transport in the same `mem` network; accepts the `AUTH` service.
    peer_b: Arc<dyn Transport>,
    members: Members,
    failed_rx: mpsc::UnboundedReceiver<DialFailed>,
    /// The event receiver keeps the channel open; there are no events in these tests.
    _events_rx: mpsc::UnboundedReceiver<MemberEvent>,
}

/// The `PeerDialer` of node A (seed A) over a stack on `mem`; B is the member we look for.
async fn setup(opts: Opts) -> Fixture {
    let net = MemNet::new();
    let secret_a = NodeSecret::from_bytes(&[SEED_A; 32]);
    let a: Arc<dyn Transport> = KeyedMem::new(&net, &secret_a);
    let stack = NetStackBuilder::new(secret_a)
        .transport(a)
        .build()
        .expect("stack built");
    let peer_b = net.transport(&NodeSecret::from_bytes(&[SEED_B; 32]));
    peer_b.serve(&[AUTH]);
    if opts.transport_closed {
        must_finish(stack.close()).await;
    }
    let (ctx, events_rx) = member_context(pid(SEED_A));
    let members = ctx.members.clone();
    let (failed_tx, failed_rx) = mpsc::unbounded_channel();
    let dialer = PeerDialer::new(pid(SEED_A), stack.clone(), ctx, failed_tx);
    Fixture {
        dialer,
        stack,
        peer_b,
        members,
        failed_rx,
        _events_rx: events_rx,
    }
}

fn member_context(me: PeerId) -> (MemberContext, mpsc::UnboundedReceiver<MemberEvent>) {
    let (events, rx) = mpsc::unbounded_channel();
    let probe = ProbeSettings {
        first_delay: Duration::from_secs(3600),
        interval_secs: Arc::new(AtomicU64::new(3600)),
        ok_probe_count: Arc::new(AtomicUsize::new(0)),
        exits: watch::channel(Default::default()).1,
        full_cycle: false,
    };
    let name = watch::channel("A".to_string()).0;
    (
        MemberContext {
            own_id: me,
            handshake_key: [7; 32],
            members: Members::default(),
            events,
            probe,
            own_name_tx: name,
        },
        rx,
    )
}

impl Fixture {
    /// B's address with the hints the network knows (a live slot).
    fn when_found_b(&mut self) {
        self.dialer.on_addr_found(PeerAddr::new(pid(SEED_B)));
    }

    /// B's address without a single hint — the key found by `hyperdht`.
    fn when_found_b_key_only(&mut self) {
        self.dialer.on_addr_found(PeerAddr::new(pid(SEED_B)));
    }

    /// No dial started (the "dial in progress" mark is free) and no failure came within `QUIET`.
    async fn then_no_dial_and_no_failure(&mut self) {
        tokio::time::sleep(QUIET).await;
        let failure = self.failed_rx.try_recv();
        assert!(
            failure.is_err(),
            "a dial failure came to the channel: {:?}",
            failure.map(|f| f.reason)
        );
        assert!(
            self.members.try_begin_dial(pid(SEED_B)),
            "B's dial started although the transport is closed"
        );
    }

    async fn close(self) {
        must_finish(self.stack.close()).await;
    }
}
