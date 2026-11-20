//! Tests of `Redial::incoming_failed`: an incoming handshake from a peer failed while its retry waits.
//! Only a waiting id is woken, and not more often than once per `REDIAL_FIRST`. Synchronous, time is passed in.

use std::time::Duration;

use crate::transport::net::{NodeSecret, PeerAddr, PeerId};
use tokio::time::Instant;

use super::*;

fn id(seed: u8) -> PeerId {
    NodeSecret::from_bytes(&[seed; 32]).peer_id()
}

/// A `Redial` where `id(1)` failed twice and waits for its next attempt.
fn waiting() -> (Redial, PeerId, Instant) {
    let now = Instant::now();
    let mut redial = Redial::default();
    let peer = id(1);
    redial.found(PeerAddr::new(peer));
    redial.started(peer);
    redial.failed(peer, now, 0, false);
    redial.started(peer);
    redial.failed(peer, now, 0, false);
    (redial, peer, now)
}

#[test]
fn incoming_failure_resets_waiting_peer() {
    // given: a waiting id with two failures
    let (mut redial, peer, now) = waiting();
    assert!(redial.next_due().unwrap() > now);

    // when: an incoming handshake from it fails
    let woken = redial.incoming_failed(peer, now);

    // then: the attempt is due now and the ladder starts over
    assert!(woken);
    assert_eq!(redial.next_due(), Some(now));
    assert_eq!(redial.take_due(now)[0].1, 1);
}

#[test]
fn incoming_failure_ignored_unless_waiting() {
    // given: an id being dialed, an idle id and an unknown id
    let now = Instant::now();
    let mut redial = Redial::default();
    redial.found(PeerAddr::new(id(1)));
    redial.started(id(1));
    redial.up(id(2));

    // when / then: none of them is woken, nothing becomes due
    assert!(!redial.incoming_failed(id(1), now));
    assert!(!redial.incoming_failed(id(2), now));
    assert!(!redial.incoming_failed(id(3), now));
    assert_eq!(redial.next_due(), None);
    assert!(redial.take_due(now + Duration::from_secs(3600)).is_empty());
}

#[test]
fn incoming_failure_rate_limited() {
    // given: a peer already woken once
    let (mut redial, peer, now) = waiting();
    assert!(redial.incoming_failed(peer, now));
    redial.take_due(now);
    redial.started(peer);
    redial.failed(peer, now + Duration::from_secs(1), 0, false);

    // when / then: a second reset within `REDIAL_FIRST` is refused, one after it is accepted
    let soon = now + REDIAL_FIRST - Duration::from_millis(1);
    assert!(!redial.incoming_failed(peer, soon));
    let later = now + REDIAL_FIRST;
    assert!(redial.incoming_failed(peer, later));
}

#[test]
fn incoming_failure_ignored_when_already_due() {
    // given: a peer whose deadline has already come
    let (mut redial, peer, now) = waiting();

    // when / then: nothing to speed up
    assert!(!redial.incoming_failed(peer, now + Duration::from_secs(3600)));
}
