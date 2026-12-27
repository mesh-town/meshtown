//! The silence limit that the streams to a node get from the `Idle` frames of its sessions.

use super::tests::state_in;
use super::*;
use crate::transport::net::idle::{IdleSwitch, LinkMode};
use crate::transport::net_hyper::idle_peers::tests::Recorder;
use crate::transport::net_hyper::table::Sessions;
use crate::transport::net_hyper::wire::write_ctrl;
use std::time::Duration;
use tokio::io::DuplexStream;
use tokio::time::sleep;

const LONG: Option<Duration> = Some(Duration::from_secs(75));

struct Started {
    core: Arc<HyperSessionState>,
    far: DuplexStream,
    library: Arc<Recorder>,
}

/// A started session; `idle_here` — this node is idle and the other one knows the idle mode.
fn session(idle_here: bool) -> Started {
    let library = Arc::new(Recorder::default());
    let table = Arc::new(Sessions::with_limits(library.clone()));
    let switch = IdleSwitch::new();
    switch.set(idle_here);
    let (tx, out) = mpsc::unbounded_channel();
    let core = state_in(tx, &switch, table, 1);
    core.table.set_idle_aware(core.peer, idle_here);
    let (near, far) = tokio::io::duplex(4096);
    spawn(core.clone(), Box::new(near), out);
    Started { core, far, library }
}

/// Sends a frame and lets the session read it.
async fn tell(far: &mut DuplexStream, on: bool) {
    write_ctrl(far, &Ctrl::Idle { on }).await.unwrap();
    sleep(Duration::from_millis(1)).await;
}

#[tokio::test(start_paused = true)]
async fn idle_frame_sets_the_limit_and_idle_off_returns_it() {
    let mut s = session(false);
    tell(&mut s.far, true).await;
    assert_eq!(s.library.calls(), [(s.core.peer, LONG)]);
    tell(&mut s.far, false).await;
    assert_eq!(s.library.limits(), [LONG, None]);
}

#[tokio::test(start_paused = true)]
async fn end_of_an_idle_session_returns_the_limit() {
    let mut dropped = session(false);
    tell(&mut dropped.far, true).await;
    drop(dropped.far);
    sleep(Duration::from_millis(1)).await;
    assert_eq!(dropped.library.limits(), [LONG, None], "stream drop");

    let mut closed = session(false);
    tell(&mut closed.far, true).await;
    closed.core.close_local(0, b"");
    assert_eq!(closed.library.limits(), [LONG, None], "close_local");

    let mut silent = session(false);
    tell(&mut silent.far, true).await;
    sleep(Duration::from_secs(74)).await;
    assert_eq!(silent.library.limits(), [LONG]);
    sleep(Duration::from_secs(2)).await;
    assert_eq!(silent.library.limits(), [LONG, None], "silence");
}

#[tokio::test(start_paused = true)]
async fn idle_frame_on_a_closed_session_leaves_no_limit() {
    let s = session(false);
    s.core.close_local(0, b"");
    s.core.set_peer_idle(true);
    assert_eq!(s.library.limits().last(), Some(&None));
}

#[tokio::test(start_paused = true)]
async fn both_sides_idle_keep_the_limit() {
    let mut s = session(true);
    tell(&mut s.far, true).await;
    let mode = *s.core.idle.watch().mode.borrow();
    assert_eq!(mode, LinkMode::IdleHere { peer_aware: true });
    assert_eq!(s.library.limits(), [LONG]);
}
