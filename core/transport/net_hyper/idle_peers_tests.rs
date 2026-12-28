//! The silence limit and the quiet mark per node: which calls the library gets.

use super::*;
use crate::node::output::log_page;
use crate::transport::net::id::NodeSecret;

const LONG: Option<Duration> = Some(Duration::from_secs(75));

/// A library that only records the calls.
#[derive(Default)]
pub(crate) struct Recorder {
    limits: Mutex<Vec<(PeerId, Option<Duration>)>>,
    quiet: Mutex<Vec<(PeerId, bool)>>,
}

impl SilenceLimits for Recorder {
    fn set_silence_limit(&self, peer: PeerId, limit: Option<Duration>) {
        self.limits.lock().unwrap().push((peer, limit));
    }

    fn set_quiet(&self, peer: PeerId, quiet: bool) {
        self.quiet.lock().unwrap().push((peer, quiet));
    }
}

impl Recorder {
    pub(crate) fn calls(&self) -> Vec<(PeerId, Option<Duration>)> {
        self.limits.lock().unwrap().clone()
    }

    fn quiet_calls(&self) -> Vec<(PeerId, bool)> {
        self.quiet.lock().unwrap().clone()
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

#[test]
fn sleeper_keeps_the_limit_after_the_last_idle_session() {
    let (idle, library) = idle_peers();
    idle.set_sleeper(peer(1), true);
    idle.set(key(1, 1, true), true);
    idle.set(key(1, 1, true), false);
    assert_eq!(library.calls(), [(peer(1), LONG)]);
}

#[test]
fn sleeper_without_sessions_has_the_limit() {
    let (idle, library) = idle_peers();
    idle.set_sleeper(peer(1), true);
    idle.set_sleeper(peer(1), false);
    assert_eq!(library.calls(), [(peer(1), LONG), (peer(1), None)]);
}

#[test]
fn unmarked_sleeper_with_an_idle_session_keeps_the_limit() {
    let (idle, library) = idle_peers();
    idle.set_sleeper(peer(1), true);
    idle.set(key(1, 1, true), true);
    idle.set_sleeper(peer(1), false);
    assert_eq!(library.limits(), [LONG]);
    idle.set(key(1, 1, true), false);
    assert_eq!(library.limits(), [LONG, None]);
}

#[test]
fn clear_forgets_sleepers() {
    let (idle, library) = idle_peers();
    idle.set_sleeper(peer(1), true);
    idle.set_sleeper(peer(2), true);
    idle.set(key(2, 1, true), true);
    idle.clear();
    let resets = &library.calls()[2..];
    assert_eq!(resets.len(), 2, "{resets:?}");
    assert!(resets.contains(&(peer(1), None)));
    assert!(resets.contains(&(peer(2), None)));
    // The mark is gone: a new session of the node sets the limit again.
    idle.set(key(1, 1, true), true);
    assert_eq!(library.calls().last(), Some(&(peer(1), LONG)));
}

#[test]
fn a_repeated_mark_calls_nothing() {
    let (idle, library) = idle_peers();
    idle.set_sleeper(peer(1), false);
    idle.set_sleeper(peer(1), true);
    idle.set_sleeper(peer(1), true);
    idle.set_sleeper(peer(1), false);
    idle.set_sleeper(peer(1), false);
    assert_eq!(library.limits(), [LONG, None]);
}

#[test]
fn the_journal_names_the_first_and_the_last_idle_session() {
    let (idle, _library) = idle_peers();
    let name = short_peer_id(&peer(231));
    let after = log_page(0, 100_000).lines.last().map_or(0, |l| l.seq);
    idle.set_sleeper(peer(231), true);
    idle.set(key(231, 1, true), true);
    idle.set(key(231, 2, true), true);
    idle.set(key(231, 1, true), false);
    idle.set(key(231, 2, true), false);
    idle.set(key(231, 2, true), false);
    idle.set_sleeper(peer(231), false);
    let lines: Vec<String> = log_page(after, 100_000)
        .lines
        .into_iter()
        .filter(|l| l.tag == "idle" && l.text.starts_with(&name))
        .map(|l| l.text)
        .collect();
    let want = [format!("{name}: idle"), format!("{name}: no longer idle")];
    assert_eq!(lines, want);
}

#[test]
fn a_node_is_quiet_from_the_first_idle_session_to_the_last() {
    let (idle, library) = idle_peers();
    idle.set(key(1, 1, true), true);
    idle.set(key(1, 2, true), true);
    idle.set(key(1, 1, true), false);
    assert_eq!(library.quiet_calls(), [(peer(1), true)]);
    idle.set(key(1, 2, true), false);
    assert_eq!(library.quiet_calls(), [(peer(1), true), (peer(1), false)]);
}

/// A sleeper that is awake has no beat: the streams to it need the keepalives of this node.
#[test]
fn a_sleeper_is_quiet_only_while_a_session_is_idle() {
    let (idle, library) = idle_peers();
    idle.set_sleeper(peer(1), true);
    assert_eq!(library.quiet_calls(), []);
    idle.set(key(1, 1, true), true);
    idle.set(key(1, 1, true), false);
    assert_eq!(library.quiet_calls(), [(peer(1), true), (peer(1), false)]);
    assert_eq!(library.limits(), [LONG]);
}

#[test]
fn clear_ends_the_quiet_of_the_idle_nodes_only() {
    let (idle, library) = idle_peers();
    idle.set_sleeper(peer(1), true);
    idle.set(key(2, 1, true), true);
    idle.clear();
    assert_eq!(library.quiet_calls(), [(peer(2), true), (peer(2), false)]);
}
