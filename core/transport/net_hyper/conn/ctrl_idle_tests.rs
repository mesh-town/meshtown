//! The control stream in idle mode: pings on the common beat. Each test has its own switch.

use super::tests::{state_with, NoDial};
use super::*;
use crate::transport::net::id::NodeSecret;
use crate::transport::net::idle::{self, IdleSwitch, LinkMode};
use crate::transport::net::transport::PeerConn;
use crate::transport::net_hyper::conn::establish::register;
use crate::transport::net_hyper::table::Sessions;
use std::time::Duration;
use tokio::io::DuplexStream;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{timeout_at, Instant};

const fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// A session and the far end of its control stream; the loops are not started.
struct Fixture {
    core: Arc<HyperSessionState>,
    out: UnboundedReceiver<Ctrl>,
    near: DuplexStream,
    far: DuplexStream,
}

fn fixture(switch: &IdleSwitch) -> Fixture {
    let (out, out_rx) = mpsc::unbounded_channel();
    let (near, far) = tokio::io::duplex(4096);
    Fixture {
        core: state_with(out, switch),
        out: out_rx,
        near,
        far,
    }
}

/// Starts the write loop only: the read loop would close a session with a silent peer.
fn start_writer(f: Fixture) -> (Arc<HyperSessionState>, DuplexStream) {
    let stream: CtrlStream = Box::new(f.near);
    let (r, w) = tokio::io::split(stream);
    let core = f.core.clone();
    crate::node::output::spawn(async move {
        let _keep = r;
        write_loop(core, w, f.out).await;
    });
    (f.core, f.far)
}

/// How many `Ping` frames arrive before `end`.
async fn pings_until(far: &mut DuplexStream, end: Instant) -> usize {
    let mut n = 0;
    while let Ok(frame) = timeout_at(end, read_ctrl(far)).await {
        assert!(matches!(frame, Ok(Ctrl::Ping)), "not a Ping: {frame:?}");
        n += 1;
    }
    n
}

fn mode_of(core: &HyperSessionState) -> LinkMode {
    *core.idle.watch().mode.borrow()
}

#[tokio::test(start_paused = true)]
async fn idle_session_pings_only_on_beat() {
    let switch = IdleSwitch::new();
    let (core, mut far) = start_writer(fixture(&switch));
    let start = Instant::now();
    switch.set(true);
    assert_eq!(pings_until(&mut far, start + secs(61)).await, 4);
    assert_eq!(mode_of(&core), LinkMode::IdleHere { peer_aware: false });
}

#[tokio::test(start_paused = true)]
async fn idle_off_returns_5s_pings_without_close() {
    let switch = IdleSwitch::new();
    let (core, mut far) = start_writer(fixture(&switch));
    switch.set(true);
    assert_eq!(pings_until(&mut far, Instant::now() + secs(7)).await, 1);
    let off = Instant::now();
    switch.set(false);
    assert_eq!(pings_until(&mut far, off + secs(4)).await, 0);
    assert_eq!(pings_until(&mut far, off + secs(6)).await, 1);
    assert_eq!(mode_of(&core), LinkMode::Normal);
    assert!(!core.is_closed());
}

#[tokio::test(start_paused = true)]
async fn idle_session_answers_ping_at_once() {
    let switch = IdleSwitch::new();
    switch.set(true);
    let f = fixture(&switch);
    let mut far = f.far;
    spawn(f.core.clone(), Box::new(f.near), f.out);
    let start = Instant::now();
    write_ctrl(&mut far, &Ctrl::Ping).await.unwrap();
    let answer = read_ctrl(&mut far).await.unwrap();
    assert!(matches!(answer, Ctrl::Pong), "{answer:?}");
    assert_eq!(start.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn session_born_idle_pings_on_next_beat() {
    let switch = IdleSwitch::new();
    switch.set(true);
    let start = Instant::now();
    let (core, mut far) = start_writer(fixture(&switch));
    assert_eq!(mode_of(&core), LinkMode::IdleHere { peer_aware: false });
    assert_eq!(pings_until(&mut far, start + secs(19)).await, 0);
    assert_eq!(pings_until(&mut far, start + secs(21)).await, 1);
}

#[tokio::test(start_paused = true)]
async fn switch_between_register_and_loops_is_seen() {
    let switch = IdleSwitch::new();
    let f = fixture(&switch);
    switch.set(true);
    let (core, mut far) = start_writer(f);
    assert_eq!(pings_until(&mut far, Instant::now() + secs(1)).await, 1);
    assert_eq!(mode_of(&core), LinkMode::IdleHere { peer_aware: false });
}

#[tokio::test(start_paused = true)]
async fn quick_on_off_keeps_the_ping_phase() {
    let switch = IdleSwitch::new();
    let start = Instant::now();
    let (core, mut far) = start_writer(fixture(&switch));
    assert_eq!(pings_until(&mut far, start + secs(3)).await, 0);
    switch.set(true);
    switch.set(false);
    assert_eq!(pings_until(&mut far, start + secs(4)).await, 0);
    assert_eq!(pings_until(&mut far, start + secs(6)).await, 1);
    assert_eq!(mode_of(&core), LinkMode::Normal);
}

#[tokio::test(start_paused = true)]
async fn another_frame_does_not_move_the_ping() {
    let switch = IdleSwitch::new();
    let start = Instant::now();
    let (core, mut far) = start_writer(fixture(&switch));
    assert_eq!(pings_until(&mut far, start + secs(3)).await, 0);
    assert!(core.send(Ctrl::Pong));
    let frame = read_ctrl(&mut far).await.unwrap();
    assert!(matches!(frame, Ctrl::Pong), "{frame:?}");
    assert_eq!(pings_until(&mut far, start + secs(4)).await, 0);
    assert_eq!(pings_until(&mut far, start + secs(6)).await, 1);
    assert_eq!(pings_until(&mut far, start + secs(11)).await, 1);
}

#[tokio::test]
async fn register_uses_the_process_switch() {
    let peer = NodeSecret::from_bytes(&[2; 32]).peer_id();
    let (conn, _out) = register(
        peer,
        1,
        true,
        Arc::new(NoDial),
        Arc::new(Sessions::new()),
        b"test",
    );
    assert!(conn.idle_watch().beat.same_channel(&idle::process().beat()));
}
