//! Tests of the per-member share of the exit cap: the reserve, the equal split, the contention window,
//! and when places or memory are tight.

use super::super::gate::{Busy, ExitLimits, StreamSlot};
use crate::transport::net::facade::test_support::pid;
use portable_atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

fn take(limits: &ExitLimits, member: u8, n: usize, now: Instant) -> Vec<Result<StreamSlot, Busy>> {
    (0..n).map(|_| limits.try_admit(pid(member), now)).collect()
}

fn places(answers: Vec<Result<StreamSlot, Busy>>) -> Vec<StreamSlot> {
    answers.into_iter().map(|a| a.expect("a place")).collect()
}

#[test]
fn alone_member_leaves_a_reserve() {
    // given: a cap of 10
    let limits = ExitLimits::fixed(10);
    let now = Instant::now();

    // when: one member asks for nine places
    let mut answers = take(&limits, 1, 9, now);
    let ninth = answers.pop().expect("nine answers");

    // then: eight are admitted and the ninth hits the reserve
    assert!(answers.iter().all(|a| a.is_ok()), "first eight admitted");
    assert!(matches!(ninth, Err(Busy::Share { held: 8, share: 8 })));
    assert_eq!(limits.live(), 8);
}

#[test]
fn newcomer_gets_a_place_while_one_member_holds_the_rest() {
    // given: member 1 holds eight of ten places
    let limits = ExitLimits::fixed(10);
    let now = Instant::now();
    let _first = places(take(&limits, 1, 8, now));

    // when: member 2 asks three times
    let mut answers = take(&limits, 2, 3, now);
    let third = answers.pop().expect("three answers");

    // then: two places are admitted and the third finds the cap full
    assert!(answers.iter().all(|a| a.is_ok()), "newcomer admitted");
    assert!(matches!(third, Err(Busy::Streams { .. })));
}

#[test]
fn freed_place_goes_to_the_member_below_share() {
    // given: members 1 and 2 hold 8 and 2 places of ten
    let limits = ExitLimits::fixed(10);
    let now = Instant::now();
    let mut first = places(take(&limits, 1, 8, now));
    let _second = places(take(&limits, 2, 2, now));

    // when: member 1 releases one place and both ask
    first.pop();
    let again = limits.try_admit(pid(1), now);
    let newcomer = limits.try_admit(pid(2), now);

    // then: member 1 is above its share of five, member 2 gets the place
    assert!(matches!(again, Err(Busy::Share { held: 7, share: 5 })));
    assert!(newcomer.is_ok(), "the member below its share wins");
}

#[test]
fn refused_member_stays_a_contender_for_the_window() {
    // given: members 1 and 3 hold 4 places each, member 2 holds 2 and was refused by the full cap
    let limits = ExitLimits::fixed(10);
    let now = Instant::now();
    let _first = places(take(&limits, 1, 4, now));
    let _third = places(take(&limits, 3, 4, now));
    let second = places(take(&limits, 2, 2, now));
    assert!(limits.try_admit(pid(2), now).is_err());

    // when: member 2 leaves and member 1 asks inside the window and after it
    drop(second);
    let inside = limits.try_admit(pid(1), now);
    let after = limits.try_admit(pid(1), now + CONTEND_WAIT);

    // then: member 1 is still held to the split of three inside the window and free of it after
    assert!(
        matches!(inside, Err(Busy::Share { held: 4, share: 4 })),
        "still contended"
    );
    assert!(after.is_ok(), "window passed");
}

const CONTEND_WAIT: Duration = Duration::from_secs(11);

#[test]
fn released_member_is_forgotten() {
    // given: two members that held places and one of them was refused
    let limits = ExitLimits::fixed(2);
    let now = Instant::now();
    let held = places(take(&limits, 1, 1, now));
    let other = places(take(&limits, 2, 1, now));
    assert!(limits.try_admit(pid(2), now).is_err());

    // when: everything is released and the window passes
    drop(held);
    drop(other);

    // then: the table keeps the refusal inside the window and nothing after it
    assert_eq!(limits.share_len(now), 1);
    assert_eq!(limits.share_len(now + CONTEND_WAIT), 0);
}

#[test]
fn one_place_limit_admits_one() {
    // given: a cap of one place
    let limits = ExitLimits::fixed(1);
    let now = Instant::now();

    // when: member 1 takes it and asks again, then member 2 asks
    let first = limits.try_admit(pid(1), now);
    let again = limits.try_admit(pid(1), now);
    let other = limits.try_admit(pid(2), now);

    // then: only the first is admitted
    assert!(first.is_ok());
    assert!(matches!(again, Err(Busy::Streams { .. })));
    assert!(matches!(other, Err(Busy::Streams { .. })));
}

#[test]
fn concurrent_admits_keep_the_share() {
    // given: a cap of ten and two threads of one member
    let limits = ExitLimits::fixed(10);
    let now = Instant::now();

    // when: each thread asks fifty times, both starting together
    let start = std::sync::Barrier::new(2);
    let slots: Vec<StreamSlot> = std::thread::scope(|s| {
        let work = || {
            start.wait();
            take(&limits, 1, 50, now)
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
        };
        let (a, b) = (s.spawn(work), s.spawn(work));
        let mut all = a.join().expect("thread a");
        all.extend(b.join().expect("thread b"));
        all
    });

    // then: exactly the member's ceiling is held
    assert_eq!(slots.len(), 8);
    assert_eq!(limits.live(), 8);
}

#[test]
fn members_are_not_split_while_places_are_free() {
    // given: a cap of 300, member 1 holds 223 places and member 2 one
    let limits = ExitLimits::fixed(300);
    let now = Instant::now();
    let _first = places(take(&limits, 1, 223, now));
    let _second = places(take(&limits, 2, 1, now));

    // when: member 1 asks for one more
    let more = limits.try_admit(pid(1), now);

    // then: it gets the place
    assert!(more.is_ok(), "places are free");
}

#[test]
fn split_starts_at_four_fifths_of_the_cap() {
    // given: a cap of 10, member 1 holds 6 places and member 2 one
    let limits = ExitLimits::fixed(10);
    let now = Instant::now();
    let _first = places(take(&limits, 1, 6, now));
    let _second = places(take(&limits, 2, 1, now));

    // when: member 1 asks twice, then member 2
    let below = limits.try_admit(pid(1), now);
    let above = limits.try_admit(pid(1), now);
    let other = limits.try_admit(pid(2), now);

    // then: the split starts at 8 places taken and stops only member 1
    assert!(below.is_ok(), "7 of 10 taken");
    assert!(matches!(above, Err(Busy::Share { held: 7, share: 5 })));
    assert!(other.is_ok(), "the member below its share");
}

const CEILING_KIB: u64 = 1000;

#[test]
fn tight_memory_stops_the_member_above_its_equal_part() {
    // given: memory at four fifths of the ceiling, member 1 holds 30 places and member 2 ten
    let limits = ExitLimits::with_rss(1000, CEILING_KIB, || 800);
    let now = Instant::now();
    let _first = places(take(&limits, 1, 30, now));
    let _second = places(take(&limits, 2, 10, now));

    // when: both ask for one more
    let above = limits.try_admit(pid(1), now);
    let below = limits.try_admit(pid(2), now);

    // then: only the member below the equal part gets it
    assert!(matches!(
        above,
        Err(Busy::Share {
            held: 30,
            share: 20
        })
    ));
    assert!(below.is_ok(), "the member below its share");
}

#[test]
fn memory_below_four_fifths_does_not_split() {
    // given: memory just below four fifths of the ceiling, the members hold 30 and 10
    let limits = ExitLimits::with_rss(1000, CEILING_KIB, || 799);
    let now = Instant::now();
    let _first = places(take(&limits, 1, 30, now));
    let _second = places(take(&limits, 2, 10, now));

    // when: member 1 asks for one more
    let more = limits.try_admit(pid(1), now);

    // then: it gets the place
    assert!(more.is_ok(), "memory is not tight");
}

#[test]
fn alone_member_fills_the_memory_up_to_the_ceiling() {
    // given: memory just below the ceiling and one member
    let limits = ExitLimits::with_rss(1000, CEILING_KIB, || 999);
    let now = Instant::now();

    // when: it asks fifty times in a row
    let answers = take(&limits, 1, 50, now);

    // then: every place is admitted
    assert_eq!(places(answers).len(), 50);
}

#[test]
fn newcomer_refused_by_memory_wins_the_freed_place() {
    // given: member 1 holds 30 places, the memory reached the ceiling and refused member 2
    static RSS: AtomicU64 = AtomicU64::new(100);
    let limits = ExitLimits::with_rss(1000, CEILING_KIB, || RSS.load(Ordering::SeqCst));
    let now = Instant::now();
    let _first = places(take(&limits, 1, 30, now));
    RSS.store(CEILING_KIB, Ordering::SeqCst);
    let later = now + NEXT_READING;
    let refused = limits.try_admit(pid(2), later);
    assert!(matches!(refused, Err(Busy::Memory { .. })));

    // when: the memory falls to four fifths and both ask
    RSS.store(800, Ordering::SeqCst);
    let later = later + NEXT_READING;
    let again = limits.try_admit(pid(1), later);
    let newcomer = limits.try_admit(pid(2), later);

    // then: member 1 is above the equal part, member 2 gets the place
    assert!(matches!(
        again,
        Err(Busy::Share {
            held: 30,
            share: 15
        })
    ));
    assert!(newcomer.is_ok(), "the refused member gets the place");
}

/// Longer than the time one memory reading is reused.
const NEXT_READING: Duration = Duration::from_secs(2);

#[test]
fn tight_memory_keeps_a_small_share_for_each_member() {
    // given: a cap of 20 with tight memory, member 1 holds 3 places and member 2 one
    let limits = ExitLimits::with_rss(20, 23, || 19);
    let now = Instant::now();
    let _first = places(take(&limits, 1, 3, now));
    let _second = places(take(&limits, 2, 1, now));

    // when: member 1 asks for seven more
    let more = take(&limits, 1, 7, now);

    // then: all are admitted, although member 1 is above the equal part
    assert!(more.iter().all(|a| a.is_ok()), "the share of a small cap");
}

#[test]
fn memory_split_applies_when_places_are_tight_too() {
    // given: a cap of 100 with tight memory, members 1 and 2 hold 45 and 35 places
    let limits = ExitLimits::with_rss(100, CEILING_KIB, || 800);
    let now = Instant::now();
    let _first = places(take(&limits, 1, 45, now));
    let _second = places(take(&limits, 2, 35, now));

    // when: both ask for one more
    let above = limits.try_admit(pid(1), now);
    let below = limits.try_admit(pid(2), now);

    // then: the places allow 50, the memory refuses at 40
    assert!(matches!(
        above,
        Err(Busy::Share {
            held: 45,
            share: 40
        })
    ));
    assert!(below.is_ok(), "the member below its share");
}
