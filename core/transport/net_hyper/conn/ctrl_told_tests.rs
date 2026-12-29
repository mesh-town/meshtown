//! A session that told the other node about the idle mode and then lost the mark "knows the idle mode".

use super::aware_tests::{frames_until, idle_frames, mark, pair, secs, session, start};
use super::*;
use crate::transport::net::idle::{IdleSwitch, LinkMode};
use tokio::io::DuplexStream;
use tokio::time::{sleep, Instant};

/// A session that said `Idle { on: true }` and then lost the mark of its peer.
async fn told_then_unmarked(switch: &IdleSwitch) -> (Arc<HyperSessionState>, DuplexStream) {
    let s = session(switch);
    mark(&s.core, true);
    let (core, mut far) = start(s);
    switch.set(true);
    let entry = frames_until(&mut far, Instant::now() + secs(1)).await;
    assert_eq!(entry[..2], [Ctrl::Idle { on: true }, Ctrl::Ping]);
    mark(&core, false);
    let unmarked = frames_until(&mut far, Instant::now() + secs(1)).await;
    assert_eq!(unmarked, []);
    (core, far)
}

#[tokio::test(start_paused = true)]
async fn exit_is_told_after_the_mark_is_lost() {
    let switch = IdleSwitch::new();
    let (_core, mut far) = told_then_unmarked(&switch).await;
    switch.set(false);
    let exit = frames_until(&mut far, Instant::now() + secs(1)).await;
    assert_eq!(exit, [Ctrl::Idle { on: false }]);
}

#[tokio::test(start_paused = true)]
async fn next_entry_needs_the_mark_again() {
    let switch = IdleSwitch::new();
    let (core, mut far) = told_then_unmarked(&switch).await;
    switch.set(false);
    frames_until(&mut far, Instant::now() + secs(1)).await;
    switch.set(true);
    let entry = frames_until(&mut far, Instant::now() + secs(1)).await;
    assert_eq!(idle_frames(&entry), 0, "{entry:?}");
    let mode = *core.idle.watch().mode.borrow();
    assert_eq!(mode, LinkMode::IdleHere { peer_aware: false });
}

/// The other node is silent while it knows that this node is idle, so this node must wait for it on the long limit.
#[tokio::test(start_paused = true)]
async fn session_without_the_mark_survives_idle_and_exit() {
    let (a, b) = pair();
    a.switch.set(true);
    sleep(secs(5)).await;
    mark(&a.core, false);
    sleep(secs(600)).await;
    assert!(!a.core.is_closed() && !b.core.is_closed());
    assert_eq!(b.mode(), LinkMode::IdleThere);
    a.switch.set(false);
    sleep(secs(120)).await;
    assert!(!a.core.is_closed() && !b.core.is_closed());
    assert_eq!((a.mode(), b.mode()), (LinkMode::Normal, LinkMode::Normal));
}
