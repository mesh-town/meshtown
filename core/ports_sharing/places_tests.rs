//! Tests for `places.rs`: the share of each member and the two sets of places.

use std::time::Instant;

use super::*;
use crate::exit::Busy;
use crate::transport::net::facade::test_support::pid;

/// `count` places of `limits` for member `seed`.
fn take(limits: &ExitLimits, seed: u8, count: usize) -> Vec<StreamSlot> {
    let now = Instant::now();
    (0..count)
        .map(|_| limits.try_admit(pid(seed), now).expect("a place"))
        .collect()
}

#[test]
fn one_member_cannot_take_every_place() {
    // given: ten places, one member holds eight
    let places = Places::new(10, 10);
    let _held = take(&places.tcp, 1, 8);

    // when: it asks for the ninth
    let ninth = places.tcp.try_admit(pid(1), Instant::now());

    // then: its share refuses it, another member gets a place
    assert!(matches!(ninth, Err(Busy::Share { held: 8, share: 8 })));
    assert!(places.tcp.try_admit(pid(2), Instant::now()).is_ok());
}

#[test]
fn all_members_together_stop_at_the_limit() {
    // given: ten places, two members hold them all
    let places = Places::new(10, 10);
    let _first = take(&places.tcp, 1, 8);
    let _second = take(&places.tcp, 2, 2);

    // when: a third member asks
    let third = places.tcp.try_admit(pid(3), Instant::now());

    // then: the limit refuses it
    assert!(matches!(
        third,
        Err(Busy::Streams {
            live: 10,
            limit: 10
        })
    ));
}

#[test]
fn tcp_and_udp_places_are_separate() {
    let places = Places::new(1, 1);
    let _tcp = take(&places.tcp, 1, 1);
    let _udp = take(&places.udp, 1, 1);
    assert_eq!((places.tcp.live(), places.udp.live()), (1, 1));
}

#[test]
fn process_places_are_one_set_with_512_and_256() {
    // given: two handles on the places of the process
    let (first, second) = (Places::process(), Places::process());
    assert_eq!(first.tcp.max_streams(), 512);
    assert_eq!(first.udp.max_streams(), 256);

    // when: a place is taken through one of each kind
    let _tcp = take(&first.tcp, 202, 1);
    let _udp = take(&first.udp, 202, 1);

    // then: the other handle sees it
    assert!(second.tcp.live() >= 1);
    assert!(second.udp.live() >= 1);
}

#[test]
fn the_busy_line_counts_the_held_back_refusals() {
    assert_eq!(
        busy_text("A", "port 80", "busy: x", 0),
        "A: port 80: busy: x"
    );
    assert_eq!(
        busy_text("A", "port 80", "busy: x", 2),
        "A: port 80: busy: x (+2 more, not logged)"
    );
}
