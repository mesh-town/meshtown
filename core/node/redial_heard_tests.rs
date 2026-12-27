//! Tests of waking a waiting retry on a `hello` (`Redial::heard`). Synchronous, time is `Instant::now()` plus
//! manual shifts.

use std::time::Duration;

use super::super::*;
use crate::node::dial_outcome::failure_line;
use crate::node::output::short_peer_id;
use crate::transport::net::contract::pid;
use crate::transport::net::{AddrHint, PeerAddr};
use tokio::time::Instant;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn address(seed: u8) -> PeerAddr {
    let mut addr = PeerAddr::new(pid(seed));
    addr.hints.push(AddrHint::Ip(
        "127.0.0.1:4000".parse().expect("valid address"),
    ));
    addr
}

/// Fails one dial of peer 1 at `now`, so that it waits for a deadline ahead.
fn fail(redial: &mut Redial, now: Instant) {
    redial.started(pid(1));
    redial.failed(pid(1), now, 0, Failure::Ordinary);
}

fn waiting(now: Instant) -> Redial {
    let mut redial = Redial::default();
    fail(&mut redial, now);
    redial
}

/// Wakes peer 1 at each of the offsets, failing the dial after each wake-up.
fn wake_at(redial: &mut Redial, start: Instant, offsets: &[u64]) {
    for &offset in offsets {
        let now = start + secs(offset);
        fail(redial, now);
        assert!(redial.heard(pid(1), now), "wake-up at {offset} s");
    }
}

/// Whether a `hello` at `offset` wakes peer 1 after its dial failed at that time.
fn wakes_at(redial: &mut Redial, start: Instant, offset: u64) -> bool {
    let now = start + secs(offset);
    fail(redial, now);
    redial.heard(pid(1), now)
}

#[test]
fn waiting_peer_is_due_now() {
    // given: a failed dial to a known address
    let now = Instant::now();
    let mut redial = Redial::default();
    redial.found(address(1));
    fail(&mut redial, now);

    // when: a hello arrives
    let woken = redial.heard(pid(1), now);

    // then: the next attempt is due now, at the same address, with the same number
    assert!(woken);
    assert_eq!(redial.take_due(now), vec![(address(1), 2)]);
}

#[test]
fn long_pause_is_cut() {
    // given: five failures, so the pause is the long one
    let now = Instant::now();
    let mut redial = Redial::default();
    for _ in 0..5 {
        fail(&mut redial, now);
    }
    assert!(redial.next_due().is_some_and(|at| at >= now + REDIAL_LONG));

    // when: a hello arrives
    assert!(redial.heard(pid(1), now));

    // then: attempt 6 is due now
    assert_eq!(redial.take_due(now), vec![(PeerAddr::new(pid(1)), 6)]);
}

#[test]
fn second_hello_within_a_minute_is_ignored() {
    let start = Instant::now();
    let mut redial = Redial::default();
    wake_at(&mut redial, start, &[0]);
    assert!(!wakes_at(&mut redial, start, 59));
    let due = redial.next_due().expect("still waiting");
    assert!(due > start + secs(59), "the pause stays");
    assert!(redial.heard(pid(1), start + secs(60)));
}

#[test]
fn gap_grows_60_120_240_300() {
    let start = Instant::now();
    let mut redial = Redial::default();
    wake_at(&mut redial, start, &[0]);
    let mut last = 0;
    for gap in [60, 120, 240, 300, 300] {
        assert!(!wakes_at(&mut redial, start, last + gap - 1), "gap {gap}");
        last += gap;
        assert!(wakes_at(&mut redial, start, last), "gap {gap}");
    }
}

#[test]
fn gap_stays_at_the_cap_after_many_wakes() {
    // given: 33 wake-ups; without the limit the next gap would shift a u32 by 32
    let start = Instant::now();
    let mut redial = Redial::default();
    let offsets: Vec<u64> = (0..33).map(|n| n * 300).collect();
    wake_at(&mut redial, start, &offsets);

    // then: the gap is still 300 s
    let last = 32 * 300;
    assert!(!wakes_at(&mut redial, start, last + 299));
    assert!(wakes_at(&mut redial, start, last + 300));
}

/// Three wake-ups leave a gap of 240 s, the last one at 180 s.
fn widened(start: Instant) -> Redial {
    let mut redial = Redial::default();
    wake_at(&mut redial, start, &[0, 60, 180]);
    redial
}

#[test]
fn up_resets_the_gap() {
    let start = Instant::now();
    let mut redial = widened(start);
    redial.up(pid(1));
    assert!(!wakes_at(&mut redial, start, 239), "one minute still holds");
    assert!(wakes_at(&mut redial, start, 240));
}

#[test]
fn down_resets_the_gap() {
    let start = Instant::now();
    let resets: [fn(&mut Redial, Instant); 2] = [
        |redial, now| {
            redial.down(pid(1), now, 0);
        },
        |redial, now| {
            redial.down_now(pid(1), now);
        },
    ];
    for reset in resets {
        let mut redial = widened(start);
        reset(&mut redial, start + secs(181));
        assert!(wakes_at(&mut redial, start, 240));
    }
}

#[test]
fn idle_dialing_and_unknown_are_left_alone() {
    let now = Instant::now();
    let mut redial = Redial::default();
    redial.up(pid(1));
    redial.started(pid(2));
    for seed in [1, 2, 3] {
        assert!(!redial.heard(pid(seed), now), "peer {seed}");
    }
    assert_eq!(redial.next_due(), None, "nothing got scheduled");
}

#[test]
fn due_peer_is_left_alone() {
    // given: the deadline has already come
    let now = Instant::now();
    let mut redial = waiting(now);
    let later = now + secs(3600);

    // when/then: there is nothing to wake, and no wake-up is counted
    assert!(!redial.heard(pid(1), later));
    fail(&mut redial, later);
    assert!(redial.heard(pid(1), later));
}

#[test]
fn short_id_finds_the_known_peer() {
    let redial = waiting(Instant::now());
    assert_eq!(redial.with_short_id(&short_peer_id(&pid(1))), vec![pid(1)]);
    assert!(redial.with_short_id(&short_peer_id(&pid(2))).is_empty());
}

/// The line of the failure of the dial that runs now, as `PeerDialer` writes it on a quiet attempt.
fn told(redial: &mut Redial, now: Instant) -> Option<String> {
    let heard = redial.is_heard_dial(pid(1));
    let (_, pause) = redial.failed(pid(1), now, 0, Failure::Ordinary);
    failure_line(&pid(1), "x", 6, pause, false, heard)
}

/// Peer 1 after a wake-up by a `hello`; its dial runs.
fn woken(now: Instant) -> Redial {
    let mut redial = waiting(now);
    assert!(redial.heard(pid(1), now));
    redial.take_due(now);
    redial
}

#[test]
fn failure_after_a_hello_is_always_told() {
    let now = Instant::now();
    let mut redial = woken(now);
    let line = told(&mut redial, now).expect("a line");
    assert!(line.starts_with("x; attempt 6, retry in "), "{line}");
}

#[test]
fn other_failures_keep_the_quiet_rule() {
    // given: the failure of the woken dial is told
    let now = Instant::now();
    let mut redial = woken(now);
    told(&mut redial, now);

    // when/then: the next ordinary failure is quiet
    redial.started(pid(1));
    assert_eq!(told(&mut redial, now), None);
}

#[test]
fn an_outcome_other_than_failure_drops_the_mark() {
    let now = Instant::now();
    let ends: [fn(&mut Redial, Instant); 3] = [
        |redial, _| redial.up(pid(1)),
        |redial, now| {
            redial.down(pid(1), now, 0);
        },
        |redial, now| {
            redial.down_now(pid(1), now);
        },
    ];
    for end in ends {
        let mut redial = woken(now);
        end(&mut redial, now);
        assert!(!redial.is_heard_dial(pid(1)));
    }
    assert!(!waiting(now).is_heard_dial(pid(1)), "no hello");
    assert!(!waiting(now).is_heard_dial(pid(2)), "unknown peer");
}
