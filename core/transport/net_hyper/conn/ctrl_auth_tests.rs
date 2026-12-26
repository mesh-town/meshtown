//! A session of the `AUTH` or `INVITE` service does not use the table mark before a handshake on it.
//! Child module of `ctrl_aware_tests.rs`: the session helpers are there.

use super::*;
use crate::transport::net::service::{AUTH, INVITE};
use crate::transport::net_hyper::conn::ctrl::tests::state_for;
use crate::transport::net_hyper::conn::establish::{
    establish_accepted_session, establish_dialed_session,
};
use crate::transport::net_hyper::conn::HyperConn;
use crate::transport::net_hyper::wire::{write_reply, Reply};

/// The session handle that the handshake gets.
fn handle(core: &Arc<HyperSessionState>) -> HyperConn {
    let (_, rx) = mpsc::channel(1);
    HyperConn {
        core: core.clone(),
        accept_rx: tokio::sync::Mutex::new(rx),
    }
}

/// A session of an idle node; the table still has the mark of the peer.
fn marked_session(switch: &IdleSwitch, service: &[u8]) -> (Arc<HyperSessionState>, DuplexStream) {
    switch.set(true);
    let table = Arc::new(Sessions::new());
    let (tx, out) = mpsc::unbounded_channel();
    let core = state_for(tx, switch, table, PEER, service);
    mark(&core, true);
    start(Unstarted { core, out })
}

#[tokio::test(start_paused = true)]
async fn auth_session_with_old_mark_waits_for_its_handshake() {
    let switch = IdleSwitch::new();
    let (core, mut far) = marked_session(&switch, AUTH.as_bytes());
    let before = frames_until(&mut far, Instant::now() + secs(1)).await;
    assert_eq!(idle_frames(&before), 0, "{before:?}");
    let conn = handle(&core);
    conn.set_idle_aware(true);
    let after = frames_until(&mut far, Instant::now() + secs(1)).await;
    assert_eq!(after, [Ctrl::Idle { on: true }, Ctrl::Ping]);
}

#[tokio::test(start_paused = true)]
async fn returned_old_peer_never_gets_idle_frame() {
    let switch = IdleSwitch::new();
    let (core, mut far) = marked_session(&switch, AUTH.as_bytes());
    let mut seen = frames_until(&mut far, Instant::now() + secs(1)).await;
    let conn = handle(&core);
    conn.set_idle_aware(false);
    seen.extend(frames_until(&mut far, Instant::now() + secs(1)).await);
    assert_eq!(idle_frames(&seen), 0, "{seen:?}");
    tell(&mut far, Ctrl::Pong).await;
    silent_limit_is(&core, &mut far, 20).await;
}

#[tokio::test(start_paused = true)]
async fn invite_session_with_old_mark_never_sends_idle() {
    let switch = IdleSwitch::new();
    let (core, mut far) = marked_session(&switch, INVITE.as_bytes());
    let seen = frames_until(&mut far, Instant::now() + secs(1)).await;
    assert_eq!(idle_frames(&seen), 0, "{seen:?}");
    assert!(!core.is_closed());
}

/// The table lock holds the writer of the mark, so the confirmation must not be visible yet.
#[tokio::test]
async fn table_has_the_mark_before_the_session_is_confirmed() {
    let switch = IdleSwitch::new();
    let table = Arc::new(Sessions::new());
    let (tx, _out) = mpsc::unbounded_channel();
    let core = state_for(tx, &switch, table.clone(), PEER, AUTH.as_bytes());
    let conn = handle(&core);
    let marks = table.idle_aware();
    let held = marks.borrow();
    let writer = std::thread::spawn(move || conn.set_idle_aware(true));
    std::thread::sleep(Duration::from_millis(100));
    let confirmed_early = core.idle.confirmed();
    drop(held);
    writer.join().unwrap();
    assert!(!confirmed_early, "confirmed before the table has the mark");
    assert!(core.idle.confirmed());
}

#[tokio::test]
async fn registered_session_reads_the_mark_of_its_table() {
    let table = Arc::new(Sessions::new());
    let made = |id, session| register(id, session, true, Arc::new(NoDial), table.clone(), b"test");
    let (first, _out1) = made(peer_id(PEER), 1);
    let (second, _out2) = made(peer_id(PEER), 2);
    let (other, _out3) = made(peer_id(3), 3);
    first.set_idle_aware(true);
    assert!(second.core.idle.peer_aware());
    assert!(!other.core.idle.peer_aware());
}

fn peer_id(byte: u8) -> crate::transport::net::id::PeerId {
    crate::transport::net::id::NodeSecret::from_bytes(&[byte; 32]).peer_id()
}

#[tokio::test]
async fn only_auth_and_invite_sessions_start_without_the_mark() {
    let cases = [
        (AUTH.as_bytes(), false),
        (INVITE.as_bytes(), false),
        (&b"other"[..], true),
    ];
    for (service, at_once) in cases {
        let peer = peer_id(PEER);
        let (near, _far) = tokio::io::duplex(4096);
        let table = Arc::new(Sessions::new());
        let dialer = Arc::new(NoDial);
        let accepted =
            establish_accepted_session(peer, 1, service, Box::new(near), dialer, table).await;
        assert_eq!(accepted.unwrap().core.idle.confirmed(), at_once);

        let (near, mut far) = tokio::io::duplex(4096);
        write_reply(&mut far, &Reply::Ack).await.unwrap();
        let table = Arc::new(Sessions::new());
        let dialer = Arc::new(NoDial);
        let dialed =
            establish_dialed_session(peer, 2, service, Box::new(near), dialer, table).await;
        assert_eq!(dialed.unwrap().core.idle.confirmed(), at_once);
    }
}
