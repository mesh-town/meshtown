//! The control stream with a node that knows the idle mode: `Idle` frames, ping silence and the 75 s limit.
//! Each session has its own switch and table.

use super::tests::{state_in, NoDial};
use super::*;
use crate::transport::net::idle::{IdleSwitch, LinkMode};
use crate::transport::net::transport::PeerConn;
use crate::transport::net_hyper::conn::establish::register;
use crate::transport::net_hyper::conn::CODE_SILENT;
use crate::transport::net_hyper::table::Sessions;
use std::sync::Mutex;
use std::time::Duration;
use tokio::io::DuplexStream;
use tokio::time::{sleep, sleep_until, timeout_at, Instant};

pub(super) const fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

pub(super) const PEER: u8 = 1;
const AWARE_HERE: LinkMode = LinkMode::IdleHere { peer_aware: true };

/// A session before its loops start.
pub(super) struct Unstarted {
    pub(super) core: Arc<HyperSessionState>,
    pub(super) out: mpsc::UnboundedReceiver<Ctrl>,
}

pub(super) fn session_in(switch: &IdleSwitch, table: Arc<Sessions>, peer_byte: u8) -> Unstarted {
    let (tx, out) = mpsc::unbounded_channel();
    Unstarted {
        core: state_in(tx, switch, table, peer_byte),
        out,
    }
}

pub(super) fn session(switch: &IdleSwitch) -> Unstarted {
    session_in(switch, Arc::new(Sessions::new()), PEER)
}

pub(super) fn mark(core: &HyperSessionState, aware: bool) {
    core.table.set_idle_aware(core.peer, aware);
}

/// Starts both loops; returns the far end of the control stream.
pub(super) fn start(s: Unstarted) -> (Arc<HyperSessionState>, DuplexStream) {
    let (near, far) = tokio::io::duplex(4096);
    spawn(s.core.clone(), Box::new(near), s.out);
    (s.core, far)
}

/// The frames that arrive before `end`.
pub(super) async fn frames_until(far: &mut DuplexStream, end: Instant) -> Vec<Ctrl> {
    let mut seen = Vec::new();
    while let Ok(frame) = timeout_at(end, read_ctrl(far)).await {
        let Ok(frame) = frame else { break };
        seen.push(frame);
    }
    sleep_until(end).await;
    seen
}

/// Sends a frame and lets the session read it.
pub(super) async fn tell(far: &mut DuplexStream, frame: Ctrl) {
    write_ctrl(far, &frame).await.unwrap();
    sleep(Duration::from_millis(1)).await;
}

async fn next(far: &mut DuplexStream) -> Ctrl {
    read_ctrl(far).await.unwrap()
}

#[path = "ctrl_auth_tests.rs"]
mod auth_tests;

/// The session lives until `limit - 1` and is closed as silent at `limit + 1`.
pub(super) async fn silent_limit_is(core: &HyperSessionState, far: &mut DuplexStream, limit: u64) {
    let from = Instant::now();
    frames_until(far, from + secs(limit - 1)).await;
    assert!(!core.is_closed(), "closed before {limit} s");
    frames_until(far, from + secs(limit + 1)).await;
    let code = core.close.get().map(|(code, _)| *code);
    assert_eq!(code, Some(CODE_SILENT), "not closed after {limit} s");
}

pub(super) fn idle_frames(frames: &[Ctrl]) -> usize {
    let is_idle = |f: &&Ctrl| matches!(f, Ctrl::Idle { .. });
    frames.iter().filter(is_idle).count()
}

#[tokio::test(start_paused = true)]
async fn unaware_session_never_sends_idle_frame() {
    let switch = IdleSwitch::new();
    let (core, mut far) = start(session(&switch));
    switch.set(true);
    let mut seen = frames_until(&mut far, Instant::now() + secs(1)).await;
    switch.set(false);
    seen.extend(frames_until(&mut far, Instant::now() + secs(1)).await);
    switch.set(true);
    seen.extend(frames_until(&mut far, Instant::now() + secs(1)).await);
    assert_eq!(idle_frames(&seen), 0, "{seen:?}");
    // a new read starts in idle mode
    tell(&mut far, Ctrl::Pong).await;
    silent_limit_is(&core, &mut far, 20).await;
}

#[tokio::test(start_paused = true)]
async fn aware_session_tells_idle_then_pings() {
    let switch = IdleSwitch::new();
    let s = session(&switch);
    mark(&s.core, true);
    let (_core, mut far) = start(s);
    sleep(secs(1)).await;
    switch.set(true);
    assert_eq!(next(&mut far).await, Ctrl::Idle { on: true });
    assert_eq!(next(&mut far).await, Ctrl::Ping);
    frames_until(&mut far, Instant::now() + secs(1)).await;
    switch.set(false);
    let after = frames_until(&mut far, Instant::now() + secs(4)).await;
    assert_eq!(after, [Ctrl::Idle { on: false }]);
}

#[tokio::test(start_paused = true)]
async fn aware_after_idle_sends_idle_then_ping() {
    let switch = IdleSwitch::new();
    let (core, mut far) = start(session(&switch));
    switch.set(true);
    frames_until(&mut far, Instant::now() + secs(1)).await;
    mark(&core, true);
    let seen = frames_until(&mut far, Instant::now() + secs(1)).await;
    assert_eq!(seen, [Ctrl::Idle { on: true }, Ctrl::Ping]);
}

#[tokio::test(start_paused = true)]
async fn session_born_idle_tells_aware_peer_at_once() {
    let switch = IdleSwitch::new();
    switch.set(true);
    let table = Arc::new(Sessions::new());
    let s = session_in(&switch, table.clone(), PEER);
    table.set_idle_aware(s.core.peer, true);
    let born_late = session_in(&switch, table, PEER);
    for s in [s, born_late] {
        let started = Instant::now();
        let (_core, mut far) = start(s);
        assert_eq!(next(&mut far).await, Ctrl::Idle { on: true });
        assert_eq!(next(&mut far).await, Ctrl::Ping);
        assert_eq!(started.elapsed(), Duration::ZERO);
    }
}

#[tokio::test(start_paused = true)]
async fn another_session_of_the_peer_gets_the_mark() {
    let switch = IdleSwitch::new();
    switch.set(true);
    let table = Arc::new(Sessions::new());
    let other = session_in(&switch, table.clone(), 3);
    let same = session_in(&switch, table.clone(), PEER);
    let (handshaken, _out) = register(same.core.peer, 2, true, Arc::new(NoDial), table, b"test");
    let (_other, mut other_far) = start(other);
    let (_same, mut far) = start(same);
    frames_until(&mut far, Instant::now() + secs(1)).await;
    handshaken.set_idle_aware(true);
    let seen = frames_until(&mut far, Instant::now() + secs(1)).await;
    assert_eq!(seen.first(), Some(&Ctrl::Idle { on: true }), "{seen:?}");
    let silent = frames_until(&mut other_far, Instant::now() + secs(1)).await;
    assert_eq!(idle_frames(&silent), 0, "{silent:?}");
}

#[tokio::test(start_paused = true)]
async fn idle_peer_gets_no_pings_and_75s() {
    let switch = IdleSwitch::new();
    let (core, mut far) = start(session(&switch));
    tell(&mut far, Ctrl::Idle { on: true }).await;
    let quiet = frames_until(&mut far, Instant::now() + secs(60)).await;
    assert_eq!(quiet, []);
    write_ctrl(&mut far, &Ctrl::Ping).await.unwrap();
    assert_eq!(next(&mut far).await, Ctrl::Pong);
    silent_limit_is(&core, &mut far, 75).await;
}

#[tokio::test(start_paused = true)]
async fn idle_off_restores_peer_pings() {
    let switch = IdleSwitch::new();
    let (core, mut far) = start(session(&switch));
    tell(&mut far, Ctrl::Idle { on: true }).await;
    sleep(secs(30)).await;
    let off = Instant::now();
    write_ctrl(&mut far, &Ctrl::Idle { on: false })
        .await
        .unwrap();
    assert_eq!(frames_until(&mut far, off + secs(4)).await, []);
    assert_eq!(frames_until(&mut far, off + secs(6)).await, [Ctrl::Ping]);
    frames_until(&mut far, off + secs(19)).await;
    assert!(!core.is_closed());
    frames_until(&mut far, off + secs(21)).await;
    assert!(core.is_closed());
}

#[tokio::test(start_paused = true)]
async fn aware_idle_side_waits_75s() {
    let switch = IdleSwitch::new();
    switch.set(true);
    let s = session(&switch);
    mark(&s.core, true);
    let (core, mut far) = start(s);
    assert_eq!(next(&mut far).await, Ctrl::Idle { on: true });
    assert_eq!(next(&mut far).await, Ctrl::Ping);
    tell(&mut far, Ctrl::Pong).await;
    silent_limit_is(&core, &mut far, 75).await;
}

#[tokio::test(start_paused = true)]
async fn peer_marked_unaware_again_gets_no_idle_frame() {
    let switch = IdleSwitch::new();
    let (core, mut far) = start(session(&switch));
    mark(&core, true);
    sleep(secs(1)).await;
    mark(&core, false);
    sleep(secs(1)).await;
    switch.set(true);
    let seen = frames_until(&mut far, Instant::now() + secs(1)).await;
    assert_eq!(idle_frames(&seen), 0, "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn aware_idle_session_pings_only_on_beat() {
    let switch = IdleSwitch::new();
    let s = session(&switch);
    mark(&s.core, true);
    let (core, mut far) = start(s);
    let entry = Instant::now();
    switch.set(true);
    let mut pings = 0;
    while let Ok(frame) = timeout_at(entry + secs(61), read_ctrl(&mut far)).await {
        if frame.unwrap() != Ctrl::Ping {
            continue;
        }
        write_ctrl(&mut far, &Ctrl::Pong).await.unwrap();
        pings += usize::from(Instant::now() > entry + secs(1));
    }
    assert_eq!(pings, 3);
    assert!(!core.is_closed());
}

/// The frames one side of a pair sent, with their times.
type Sent = Arc<Mutex<Vec<(Instant, Ctrl)>>>;

pub(super) struct Side {
    pub(super) switch: IdleSwitch,
    pub(super) core: Arc<HyperSessionState>,
    sent: Sent,
}

impl Side {
    pub(super) fn mode(&self) -> LinkMode {
        *self.core.idle.watch().mode.borrow()
    }
}

/// Copies frames from `from` to `to` and records them; ends with either stream.
async fn relay(
    mut from: tokio::io::ReadHalf<DuplexStream>,
    mut to: tokio::io::WriteHalf<DuplexStream>,
    sent: Sent,
) {
    while let Ok(frame) = read_ctrl(&mut from).await {
        sent.lock().unwrap().push((Instant::now(), frame.clone()));
        if write_ctrl(&mut to, &frame).await.is_err() {
            return;
        }
    }
}

/// Two started sessions that know the idle mode of each other.
pub(super) fn pair() -> (Side, Side) {
    let side = || {
        let switch = IdleSwitch::new();
        let s = session(&switch);
        mark(&s.core, true);
        let (core, far) = start(s);
        let sent = Sent::default();
        (Side { switch, core, sent }, tokio::io::split(far))
    };
    let (a, (a_read, a_write)) = side();
    let (b, (b_read, b_write)) = side();
    crate::node::output::spawn(relay(a_read, b_write, a.sent.clone()));
    crate::node::output::spawn(relay(b_read, a_write, b.sent.clone()));
    (a, b)
}

#[tokio::test(start_paused = true)]
async fn entering_idle_with_aware_peer_survives() {
    let (a, b) = pair();
    sleep(Duration::from_millis(9_900)).await;
    let entry = Instant::now();
    a.switch.set(true);
    sleep(secs(600)).await;
    assert!(!a.core.is_closed() && !b.core.is_closed());
    assert_eq!(b.mode(), LinkMode::IdleThere);
    let late = entry + secs(1);
    let from_b = b.sent.lock().unwrap();
    let pinged = |(at, f): &(Instant, Ctrl)| *at > late && *f == Ctrl::Ping;
    assert!(
        !from_b.iter().any(pinged),
        "the peer of an idle node pinged"
    );
}

#[tokio::test(start_paused = true)]
async fn both_sides_idle_survive() {
    let (a, b) = pair();
    sleep(secs(3)).await;
    a.switch.set(true);
    sleep(secs(7)).await;
    b.switch.set(true);
    sleep(secs(600)).await;
    assert!(!a.core.is_closed() && !b.core.is_closed());
    assert_eq!((a.mode(), b.mode()), (AWARE_HERE, AWARE_HERE));
}

#[tokio::test(start_paused = true)]
async fn leaving_idle_survives() {
    let (a, b) = pair();
    a.switch.set(true);
    b.switch.set(true);
    sleep(secs(600)).await;
    a.switch.set(false);
    sleep(secs(120)).await;
    assert!(!a.core.is_closed() && !b.core.is_closed());
    assert_eq!(a.mode(), LinkMode::IdleThere);
    b.switch.set(false);
    sleep(secs(120)).await;
    assert!(!a.core.is_closed() && !b.core.is_closed());
    assert_eq!((a.mode(), b.mode()), (LinkMode::Normal, LinkMode::Normal));
}
