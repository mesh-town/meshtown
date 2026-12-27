//! The handshake marks the connection with the idle mode support of the peer, before `Up`.
//! Child module of `handshake_peer_tests.rs`: `Fixture`, `setup` and the other helpers are there.

use super::*;
use crate::transport::net::{BoxFuture, LinkInfo, NetResult, StreamPair};
use std::sync::Mutex;

type Events = Arc<Mutex<mpsc::UnboundedReceiver<MemberEvent>>>;

/// One call of `set_idle_aware` and the number of events that were queued at that moment.
type Calls = Arc<Mutex<Vec<(bool, usize)>>>;

/// The calls of `set_sleeper`: the value, the queued events and the earlier calls of `set_idle_aware`.
type SleeperCalls = Arc<Mutex<Vec<(bool, usize, usize)>>>;

/// A real connection that records the calls of `set_idle_aware` and `set_sleeper`.
struct PeerConnSpy {
    sleeper_calls: SleeperCalls,
    inner: Arc<dyn PeerConn>,
    events: Events,
    calls: Calls,
}

impl PeerConn for PeerConnSpy {
    fn peer(&self) -> PeerId {
        self.inner.peer()
    }

    fn stable_id(&self) -> u64 {
        self.inner.stable_id()
    }

    fn open(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        self.inner.open()
    }

    fn accept(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        self.inner.accept()
    }

    fn link(&self) -> LinkInfo {
        self.inner.link()
    }

    fn close(&self, code: u32, reason: &[u8]) {
        self.inner.close(code, reason)
    }

    fn closed(&self) -> BoxFuture<'_, ()> {
        self.inner.closed()
    }

    fn set_sleeper(&self, sleeper: bool) {
        let queued = self.events.lock().unwrap().len();
        let aware_before = self.calls.lock().unwrap().len();
        let call = (sleeper, queued, aware_before);
        self.sleeper_calls.lock().unwrap().push(call);
    }

    fn set_idle_aware(&self, aware: bool) {
        let queued = self.events.lock().unwrap().len();
        self.calls.lock().unwrap().push((aware, queued));
    }
}

/// Wraps the connection of a side; returns its calls and its event queue.
fn spy(side: &mut Side) -> (Calls, Events) {
    let (calls, _, events) = spy_all(side);
    (calls, events)
}

fn spy_all(side: &mut Side) -> (Calls, SleeperCalls, Events) {
    let (_, unused) = mpsc::unbounded_channel();
    let events = Arc::new(Mutex::new(std::mem::replace(&mut side.events, unused)));
    let calls = Calls::default();
    let sleeper_calls = SleeperCalls::default();
    side.conn = Arc::new(PeerConnSpy {
        sleeper_calls: sleeper_calls.clone(),
        inner: side.conn.clone(),
        events: events.clone(),
        calls: calls.clone(),
    });
    (calls, sleeper_calls, events)
}

fn then_one_call_before_up(calls: &Calls, events: &Events, aware: bool) {
    assert_eq!(*calls.lock().unwrap(), [(aware, 0)]);
    let first = events.lock().unwrap().try_recv();
    assert!(matches!(first, Ok(MemberEvent::Up { .. })), "no Up");
}

#[tokio::test]
async fn handshake_marks_both_sides_aware() {
    let mut fx = setup(Opts::default()).await;
    let (ini_calls, ini_events) = spy(&mut fx.ini);
    let (res_calls, res_events) = spy(&mut fx.res);
    let (initiated, responded) = fx.when_handshaking().await;
    assert!(initiated.is_ok(), "initiate: {initiated:?}");
    assert!(responded.is_ok(), "respond: {responded:?}");
    then_one_call_before_up(&ini_calls, &ini_events, true);
    then_one_call_before_up(&res_calls, &res_events, true);
}

#[tokio::test]
async fn old_peer_is_marked_unaware() {
    for tail in [name_frame(NAME_A), Vec::new()] {
        let mut fx = setup(Opts::default()).await;
        let (calls, events) = spy(&mut fx.res);
        let named = !tail.is_empty();
        let (_, responded) = tokio::join!(
            must_finish(fx.raw_initiator(tail)),
            must_finish(respond(&fx.res.conn, &fx.res.ctx))
        );
        assert!(responded.is_ok(), "respond: {responded:?}");
        then_one_call_before_up(&calls, &events, false);
        let name = fx.res.ctx.members.name_of(fx.ini.ctx.own_id);
        assert_eq!(name, named.then(|| NAME_A.to_string()));
    }
}

#[tokio::test]
async fn old_responder_is_marked_unaware() {
    let mut fx = setup(Opts::default()).await;
    let (calls, events) = spy(&mut fx.ini);
    let (initiated, _) = tokio::join!(
        must_finish(initiate(&fx.ini.conn, &fx.ini.ctx)),
        must_finish(fx.raw_responder_without_name())
    );
    assert!(initiated.is_ok(), "initiate: {initiated:?}");
    then_one_call_before_up(&calls, &events, false);
}

/// The calls on the responder after a raw initiator sent `tail`.
async fn respond_to_tail(fx: &mut Fixture, tail: Vec<u8>) -> (Calls, Events) {
    let (calls, events) = spy(&mut fx.res);
    let (_, responded) = tokio::join!(
        must_finish(fx.raw_initiator(tail)),
        must_finish(respond(&fx.res.conn, &fx.res.ctx))
    );
    assert!(responded.is_ok(), "respond: {responded:?}");
    (calls, events)
}

#[tokio::test]
async fn second_connection_updates_the_mark() {
    let mut fx = setup(Opts::default()).await;
    fx.res.ctx.members.add_verified_conn(fx.ini.ctx.own_id);
    let (calls, events) = respond_to_tail(&mut fx, name_frame(NAME_A)).await;
    assert_eq!(*calls.lock().unwrap(), [(false, 0)]);
    assert!(events.lock().unwrap().try_recv().is_err(), "a second Up");
}

#[tokio::test]
async fn other_feature_bits_do_not_mean_idle() {
    for (bits, aware) in [(0x02, false), (0x03, true)] {
        let mut fx = setup(Opts::default()).await;
        let mut tail = name_frame(NAME_A);
        tail.push(bits);
        let (calls, events) = respond_to_tail(&mut fx, tail).await;
        then_one_call_before_up(&calls, &events, aware);
    }
}

#[tokio::test]
async fn handshake_marks_a_sleeper_before_up() {
    for (bits, sleeper) in [(Some(0x03), true), (Some(0x01), false), (None, false)] {
        let mut fx = setup(Opts::default()).await;
        let mut tail = name_frame(NAME_A);
        tail.extend(bits);
        let (_, calls, _events) = spy_all(&mut fx.res);
        let (_, responded) = tokio::join!(
            must_finish(fx.raw_initiator(tail)),
            must_finish(respond(&fx.res.conn, &fx.res.ctx))
        );
        assert!(responded.is_ok(), "respond: {responded:?}");
        assert_eq!(*calls.lock().unwrap(), [(sleeper, 0, 0)], "{bits:?}");
    }
}
