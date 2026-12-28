//! A session with a node that can fall asleep without a notice: the 75 s limit with no `Idle` frame.

use super::aware_tests::{
    frames_until, idle_frames, secs, session, session_in, silent_limit_is, start, tell, Unstarted,
    PEER,
};
use super::tests::{state_for, NoDial};
use super::*;
use crate::transport::net::id::NodeSecret;
use crate::transport::net::idle::{IdleSwitch, LinkMode};
use crate::transport::net::service::AUTH;
use crate::transport::net::transport::PeerConn;
use crate::transport::net_hyper::conn::establish::register;
use crate::transport::net_hyper::table::Sessions;
use std::time::Duration;
use tokio::io::DuplexStream;
use tokio::time::{sleep, Instant};

fn mode_of(core: &HyperSessionState) -> LinkMode {
    *core.idle.watch().mode.borrow()
}

fn mark(core: &HyperSessionState, sleeper: bool) {
    core.table.set_sleeper(core.peer, sleeper);
}

#[tokio::test(start_paused = true)]
async fn silent_sleeper_lives_74_s_and_is_closed_after_76_s() {
    let switch = IdleSwitch::new();
    // The mark is there before the first read starts.
    let table = Arc::new(Sessions::new());
    table.set_sleeper(session(&switch).core.peer, true);
    let (core, mut far) = start(session_in(&switch, table, PEER));
    silent_limit_is(&core, &mut far, 75).await;

    let (core, mut far) = start(session(&switch));
    silent_limit_is(&core, &mut far, 20).await;
}

#[tokio::test(start_paused = true)]
async fn mark_on_a_live_session_changes_its_mode() {
    let switch = IdleSwitch::new();
    let table = Arc::new(Sessions::new());
    let s = session_in(&switch, table.clone(), PEER);
    let (handshaken, _out) = register(s.core.peer, 2, true, Arc::new(NoDial), table, b"test");
    let (core, mut far) = start(s);
    sleep(secs(1)).await;
    assert_eq!(mode_of(&core), LinkMode::Normal);
    handshaken.set_sleeper(true);
    sleep(Duration::from_millis(1)).await;
    assert_eq!(mode_of(&core), LinkMode::SleeperThere);
    // A new read starts with the long limit.
    tell(&mut far, Ctrl::Pong).await;
    frames_until(&mut far, Instant::now() + secs(60)).await;
    assert!(!core.is_closed());
    handshaken.set_sleeper(false);
    sleep(Duration::from_millis(1)).await;
    assert_eq!(mode_of(&core), LinkMode::Normal);
}

#[tokio::test(start_paused = true)]
async fn mark_from_an_earlier_session_works_at_the_start() {
    let switch = IdleSwitch::new();
    for service in [&b"test"[..], AUTH.as_bytes()] {
        let table = Arc::new(Sessions::new());
        let (tx, out) = mpsc::unbounded_channel();
        let earlier = state_for(tx.clone(), &switch, table.clone(), PEER, service);
        mark(&earlier, true);
        let core = state_for(tx, &switch, table, PEER, service);
        assert_eq!(mode_of(&core), LinkMode::SleeperThere);
        let (core, mut far) = start(Unstarted { core, out });
        let seen = frames_until(&mut far, Instant::now() + secs(1)).await;
        assert_eq!(idle_frames(&seen), 0, "{seen:?}");
        assert_eq!(mode_of(&core), LinkMode::SleeperThere);
    }
}

#[tokio::test(start_paused = true)]
async fn idle_frame_of_a_sleeper_gives_idle_there_and_back() {
    let switch = IdleSwitch::new();
    let s = session(&switch);
    mark(&s.core, true);
    let (core, mut far) = start(s);
    tell(&mut far, Ctrl::Idle { on: true }).await;
    assert_eq!(mode_of(&core), LinkMode::IdleThere);
    tell(&mut far, Ctrl::Idle { on: false }).await;
    assert_eq!(mode_of(&core), LinkMode::SleeperThere);
}

/// A session with a node that can fall asleep, 5 s after its start.
async fn sleeper_after_5_s(switch: &IdleSwitch) -> (Arc<HyperSessionState>, DuplexStream) {
    let s = session(switch);
    mark(&s.core, true);
    let (core, mut far) = start(s);
    frames_until(&mut far, Instant::now() + secs(5)).await;
    (core, far)
}

#[tokio::test(start_paused = true)]
async fn a_new_handshake_ends_a_silent_session() {
    let switch = IdleSwitch::new();
    let (core, mut far) = sleeper_after_5_s(&switch).await;
    mark(&core, true);
    silent_limit_is(&core, &mut far, 20).await;
}

#[tokio::test(start_paused = true)]
async fn a_new_handshake_ends_a_silent_session_that_started_after_the_mark() {
    let switch = IdleSwitch::new();
    let s = session(&switch);
    let table = s.core.table.clone();
    table.set_sleeper(s.core.peer, true);
    let (core, mut far) = start(session_in(&switch, table, PEER));
    frames_until(&mut far, Instant::now() + secs(5)).await;
    mark(&core, true);
    silent_limit_is(&core, &mut far, 20).await;
}

/// The frames that the session sends in the second after `change`.
async fn sent_after(far: &mut DuplexStream, change: impl FnOnce()) -> Vec<Ctrl> {
    // Away from the timer `Ping`.
    frames_until(far, Instant::now() + secs(1)).await;
    change();
    frames_until(far, Instant::now() + secs(1)).await
}

#[tokio::test(start_paused = true)]
async fn a_new_handshake_asks_for_a_frame_at_once() {
    let switch = IdleSwitch::new();
    let (core, mut far) = sleeper_after_5_s(&switch).await;
    assert_eq!(
        sent_after(&mut far, || mark(&core, true)).await,
        [Ctrl::Ping]
    );
    let other = NodeSecret::from_bytes(&[77; 32]).peer_id();
    let of_other = || core.table.set_sleeper(other, true);
    assert_eq!(sent_after(&mut far, of_other).await, []);
}

#[tokio::test(start_paused = true)]
async fn a_new_handshake_asks_an_idle_node_for_nothing() {
    let switch = IdleSwitch::new();
    let (core, mut far) = sleeper_after_5_s(&switch).await;
    tell(&mut far, Ctrl::Idle { on: true }).await;
    assert_eq!(sent_after(&mut far, || mark(&core, true)).await, []);
}

#[tokio::test(start_paused = true)]
async fn a_handshake_of_another_node_does_not_shorten() {
    let switch = IdleSwitch::new();
    let (core, mut far) = sleeper_after_5_s(&switch).await;
    let other = NodeSecret::from_bytes(&[77; 32]).peer_id();
    core.table.set_sleeper(other, true);
    core.table.set_sleeper(other, true);
    silent_limit_is(&core, &mut far, 70).await;
}

#[tokio::test(start_paused = true)]
async fn a_session_that_answers_survives_a_new_handshake() {
    let switch = IdleSwitch::new();
    let (core, mut far) = sleeper_after_5_s(&switch).await;
    mark(&core, true);
    frames_until(&mut far, Instant::now() + secs(10)).await;
    tell(&mut far, Ctrl::Pong).await;
    silent_limit_is(&core, &mut far, 75).await;
}

#[tokio::test(start_paused = true)]
async fn a_new_handshake_does_not_shorten_idle_there() {
    let switch = IdleSwitch::new();
    let (core, mut far) = sleeper_after_5_s(&switch).await;
    tell(&mut far, Ctrl::Idle { on: true }).await;
    mark(&core, true);
    silent_limit_is(&core, &mut far, 75).await;
}

#[tokio::test(start_paused = true)]
async fn first_mark_works_in_the_middle_of_a_read() {
    let switch = IdleSwitch::new();
    let (core, mut far) = start(session(&switch));
    frames_until(&mut far, Instant::now() + secs(10)).await;
    mark(&core, true);
    silent_limit_is(&core, &mut far, 65).await;
}

#[tokio::test(start_paused = true)]
async fn a_shorter_limit_gives_20_s_from_the_change() {
    let switch = IdleSwitch::new();
    let (core, mut far) = sleeper_after_5_s(&switch).await;
    frames_until(&mut far, Instant::now() + secs(45)).await;
    mark(&core, false);
    silent_limit_is(&core, &mut far, 20).await;
}

#[tokio::test(start_paused = true)]
async fn another_mode_drops_the_effect_of_a_handshake() {
    let switch = IdleSwitch::new();
    let (core, mut far) = sleeper_after_5_s(&switch).await;
    core.table.set_idle_aware(core.peer, true);
    mark(&core, true);
    frames_until(&mut far, Instant::now() + secs(5)).await;
    switch.set(true);
    silent_limit_is(&core, &mut far, 65).await;
}
