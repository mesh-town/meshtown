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
    redial.failed(peer, now, 0, Failure::Silent);
    redial.started(peer);
    redial.failed(peer, now, 0, Failure::Silent);
    (redial, peer, now)
}

#[test]
fn incoming_failure_makes_waiting_peer_due_now() {
    // given: a waiting id with two failures
    let (mut redial, peer, now) = waiting();
    assert!(redial.next_due().unwrap() > now);

    // when: an incoming handshake from it fails
    let woken = redial.incoming_failed(peer, now);

    // then: the attempt is due now and the failure count is kept
    assert!(woken);
    assert_eq!(redial.next_due(), Some(now));
    assert_eq!(redial.take_due(now)[0].1, 3);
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
    redial.failed(peer, now + Duration::from_secs(1), 0, Failure::Silent);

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

#[test]
fn mutual_refusal_reaches_the_long_pause() {
    // given: a waiting peer
    let (mut redial, peer, now) = waiting();

    // when: every failure is followed by a counter-dial 6 s later
    let mut now = now;
    let (mut woken, mut failures, mut long) = (0, 2, false);
    for _ in 0..40 {
        now += Duration::from_secs(6);
        if redial.incoming_failed(peer, now) {
            woken += 1;
            redial.started(peer);
            failures += 1;
            long = redial.failed(peer, now, 0, Failure::Silent).1 >= REDIAL_LONG;
        } else if let Some(at) = redial.next_due() {
            // the plain schedule takes over
            now = at;
            redial.take_due(now);
            redial.started(peer);
            failures += 1;
            long = redial.failed(peer, now, 0, Failure::Silent).1 >= REDIAL_LONG;
        }
        if long {
            break;
        }
    }

    // then: the burst is capped and the long pause is reached in time
    assert!(woken <= COUNTER_BURST);
    assert!(long);
    assert!(failures <= REDIAL_LONG_AFTER + COUNTER_BURST + 1);
}

/// Exhausts the burst: three counter-dials, the fourth is refused.
fn exhaust_burst(redial: &mut Redial, peer: PeerId, mut now: Instant) -> Instant {
    for _ in 0..COUNTER_BURST {
        now += Duration::from_secs(6);
        assert!(redial.incoming_failed(peer, now));
        redial.started(peer);
        redial.failed(peer, now, 0, Failure::Silent);
    }
    now += Duration::from_secs(6);
    assert!(!redial.incoming_failed(peer, now));
    now
}

#[test]
fn counter_burst_recovers_after_the_long_pause() {
    // given: a peer whose burst is used up
    let (mut redial, peer, now) = waiting();
    let now = exhaust_burst(&mut redial, peer, now);

    // when: the long pause has passed and the peer is waiting again
    let later = now + REDIAL_LONG;
    redial.started(peer);
    redial.failed(peer, later, 0, Failure::Silent);

    // then: a counter-dial is allowed again
    assert!(redial.incoming_failed(peer, later + Duration::from_secs(6)));
}

#[test]
fn counter_burst_stays_used_up_through_the_long_pause() {
    // given: a peer whose burst is used up; the last allowed counter-dial was 6 s before `after`
    let (mut redial, peer, now) = waiting();
    let after = exhaust_burst(&mut redial, peer, now);
    let last = after - Duration::from_secs(6);
    let edge = last + REDIAL_LONG;

    // when / then: the peer keeps failing towards us every 6 s, and no counter-dial is allowed during the pause
    let mut t = after;
    while t + Duration::from_secs(6) < edge {
        t += Duration::from_secs(6);
        assert!(!redial.incoming_failed(peer, t));
    }

    // when: the planned dial fails just before the series expires
    redial.started(peer);
    redial.failed(peer, edge - Duration::from_millis(1), 0, Failure::Silent);

    // then: the series expires exactly `REDIAL_LONG` after the last counter-dial
    assert!(!redial.incoming_failed(peer, edge - Duration::from_millis(1)));
    assert!(redial.incoming_failed(peer, edge));
}

#[test]
fn success_clears_the_counter_burst() {
    // given: a peer whose burst is used up
    let (mut redial, peer, now) = waiting();
    let now = exhaust_burst(&mut redial, peer, now);

    // when: it connects, then fails again
    redial.up(peer);
    redial.started(peer);
    redial.failed(peer, now, 0, Failure::Silent);

    // then: a counter-dial is allowed right away
    assert!(redial.incoming_failed(peer, now + Duration::from_secs(2)));
}

#[test]
fn failed_counter_dial_retries_within_40_s() {
    // given: a peer on its 5th failure (the ordinary pause is `REDIAL_LONG`)
    let (mut redial, peer, now) = waiting();
    for _ in 0..2 {
        redial.started(peer);
        redial.failed(peer, now, 0, Failure::Silent);
    }
    let now = now + Duration::from_secs(10);

    // when: a counter-dial starts and fails
    assert!(redial.incoming_failed(peer, now));
    redial.started(peer);
    let (attempt, pause) = redial.failed(peer, now, u32::MAX, Failure::Silent);

    // then: the next attempt is within 40 s
    assert_eq!(attempt, 5);
    assert!(pause <= COUNTER_RETRY, "pause {pause:?}");
    assert!(redial.next_due().unwrap() <= now + COUNTER_RETRY);
}

#[test]
fn plain_failure_after_a_counter_retry_keeps_the_ladder() {
    // given: a counter-dial that failed with the short pause
    let (mut redial, peer, now) = waiting();
    assert!(redial.incoming_failed(peer, now));
    redial.started(peer);
    redial.failed(peer, now, 0, Failure::Silent);

    // when: the ordinary dial after it fails too
    let later = now + COUNTER_RETRY;
    assert_eq!(redial.take_due(later).len(), 1);
    let (attempt, pause) = redial.failed(peer, later, 0, Failure::Silent);

    // then: the ladder is the ordinary one
    assert_eq!(attempt, 4);
    assert_eq!(pause, redial_pause(4, 0));
    redial.started(peer);
    let (attempt, pause) = redial.failed(peer, later, 0, Failure::Silent);
    assert_eq!(attempt, 5);
    assert!(pause >= REDIAL_LONG);
}

#[test]
fn counter_burst_capped_with_short_retries() {
    // given: a waiting peer
    let (mut redial, peer, start) = waiting();
    let mut allowed = 0;

    // when: counter-dials come every 6 s, each failing with a short retry
    for k in 0..20u64 {
        let now = start + Duration::from_secs(6 * k);
        if redial.incoming_failed(peer, now) {
            allowed += 1;
            redial.started(peer);
            redial.failed(peer, now, 0, Failure::Silent);
        }
    }

    // then: no more than `COUNTER_BURST` in 600 s
    assert_eq!(allowed, COUNTER_BURST);
    let fourth = start + Duration::from_secs(6 * 20);
    assert!(!redial.incoming_failed(peer, fourth));
}

#[test]
fn unlisted_failure_ignores_the_counter_retry() {
    // given: a peer on its 5th failure, where the unlisted ladder (60 s) and the counter retry (40 s) differ
    let (mut redial, peer, now) = waiting();
    for _ in 0..2 {
        redial.started(peer);
        redial.failed(peer, now, 0, Failure::Silent);
    }
    let now = now + Duration::from_secs(10);
    assert!(redial.incoming_failed(peer, now));
    redial.started(peer);

    // when: the counter-dial fails as unlisted
    let (attempt, pause) = redial.failed(peer, now, 0, Failure::Unlisted);

    // then: the unlisted ladder applies, not the counter cap
    assert_eq!(attempt, 5);
    assert_eq!(pause, ladder_pause(5, 0));
    assert!(pause > COUNTER_RETRY, "pause {pause:?}");
}

#[test]
fn up_clears_last_counter() {
    // given: a counter-dial at t, then the peer comes up and fails again
    let (mut redial, peer, t) = waiting();
    assert!(redial.incoming_failed(peer, t));
    let t1 = t + Duration::from_secs(1);
    redial.up(peer);
    redial.started(peer);
    redial.failed(peer, t1, 0, Failure::Silent);

    // when / then: a new incoming failure 2 s after the old counter-dial is allowed
    assert!(redial.incoming_failed(peer, t + Duration::from_secs(2)));
}

#[test]
fn is_counter_dial_follows_the_flag() {
    // given: a waiting id, and an id nobody knows
    let (mut redial, peer, now) = waiting();
    assert!(!redial.is_counter_dial(peer));
    assert!(!redial.is_counter_dial(id(9)));

    // when / then: the flag is up after a counter-dial and down after the failure
    assert!(redial.incoming_failed(peer, now));
    assert!(redial.is_counter_dial(peer));
    redial.started(peer);
    redial.failed(peer, now, 0, Failure::Silent);
    assert!(!redial.is_counter_dial(peer));
}

#[test]
fn answered_alone_counter_dial_keeps_the_counter_retry() {
    // given: four failures, then a counter-dial
    let (mut redial, peer, now) = waiting();
    for _ in 0..2 {
        redial.started(peer);
        redial.failed(peer, now, 0, Failure::AnsweredAlone);
    }
    let now = now + Duration::from_secs(10);
    assert!(redial.incoming_failed(peer, now));
    redial.started(peer);

    // when
    let (attempt, pause) = redial.failed(peer, now, u32::MAX, Failure::AnsweredAlone);

    // then
    assert_eq!(attempt, 5);
    assert!(pause <= COUNTER_RETRY, "pause {pause:?}");
}
