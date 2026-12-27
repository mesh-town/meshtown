//! The silence limit per node: which calls the library gets.

use super::*;
use crate::transport::net::id::NodeSecret;

const LONG: Option<Duration> = Some(Duration::from_secs(75));

/// A library that only records the calls.
#[derive(Default)]
pub(crate) struct Recorder(Mutex<Vec<(PeerId, Option<Duration>)>>);

impl SilenceLimits for Recorder {
    fn set_silence_limit(&self, peer: PeerId, limit: Option<Duration>) {
        self.0.lock().unwrap().push((peer, limit));
    }
}

impl Recorder {
    pub(crate) fn calls(&self) -> Vec<(PeerId, Option<Duration>)> {
        self.0.lock().unwrap().clone()
    }

    /// The limits of all calls, in order.
    pub(crate) fn limits(&self) -> Vec<Option<Duration>> {
        self.calls().into_iter().map(|(_, limit)| limit).collect()
    }
}

fn peer(n: u8) -> PeerId {
    NodeSecret::from_bytes(&[n; 32]).peer_id()
}

fn key(n: u8, session: u64, numbered_by_us: bool) -> SessionKey {
    SessionKey {
        peer: peer(n),
        session,
        numbered_by_us,
    }
}

fn idle_peers() -> (IdlePeers, Arc<Recorder>) {
    let recorder = Arc::new(Recorder::default());
    (IdlePeers::new(recorder.clone()), recorder)
}

#[test]
fn first_idle_session_sets_the_limit_and_the_last_one_clears_it() {
    let (idle, library) = idle_peers();
    idle.set(key(1, 1, true), true);
    idle.set(key(1, 2, true), true);
    idle.set(key(1, 1, true), false);
    assert_eq!(library.limits(), [LONG]);
    idle.set(key(1, 2, true), false);
    assert_eq!(library.limits(), [LONG, None]);
}

#[test]
fn a_repeated_frame_calls_nothing() {
    let (idle, library) = idle_peers();
    idle.set(key(1, 1, true), false);
    idle.set(key(1, 1, true), true);
    idle.set(key(1, 1, true), true);
    idle.set(key(1, 1, true), false);
    idle.set(key(1, 1, true), false);
    assert_eq!(library.limits(), [LONG, None]);
}

#[test]
fn idle_of_one_peer_does_not_touch_another() {
    let (idle, library) = idle_peers();
    idle.set(key(1, 1, true), true);
    idle.set(key(2, 1, true), true);
    idle.set(key(1, 1, true), false);
    assert_eq!(
        library.calls(),
        [(peer(1), LONG), (peer(2), LONG), (peer(1), None)]
    );
}

#[test]
fn clear_resets_every_peer() {
    let (idle, library) = idle_peers();
    idle.set(key(1, 1, true), true);
    idle.set(key(2, 1, true), true);
    idle.clear();
    idle.clear();
    let resets = &library.calls()[2..];
    assert_eq!(resets.len(), 2, "{resets:?}");
    assert!(resets.contains(&(peer(1), None)));
    assert!(resets.contains(&(peer(2), None)));
}

#[test]
fn sessions_with_the_same_number_from_both_sides_are_two() {
    let (idle, library) = idle_peers();
    idle.set(key(1, 1, true), true);
    idle.set(key(1, 1, false), true);
    idle.set(key(1, 1, true), false);
    assert_eq!(library.limits(), [LONG]);
}
