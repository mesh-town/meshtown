//! Dial slots: the wait for one, the move to a slow one, and the release.

use super::*;
use std::time::Duration;
use tokio::time::timeout;

fn free(slots: &DialSlots) -> (usize, usize) {
    (slots.free(), slots.free_slow())
}

#[tokio::test(start_paused = true)]
async fn ninth_dial_waits_for_a_slot() {
    // given: every normal slot is taken
    let slots = DialSlots::default();
    let mut taken: Vec<DialSlot> = (0..DIAL_SLOTS).map(|_| slots.take_now()).collect();
    let ninth = slots.take();
    tokio::pin!(ninth);
    assert!(timeout(Duration::from_secs(10), &mut ninth).await.is_err());
    // when
    taken.pop();
    // then
    assert!(timeout(Duration::from_secs(1), ninth).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn wait_for_a_slot_ends_at_its_limit() {
    // given: every normal slot is taken
    let slots = DialSlots::default();
    let _taken: Vec<DialSlot> = (0..DIAL_SLOTS).map(|_| slots.take_now()).collect();
    let started = tokio::time::Instant::now();
    // when
    let ninth = slots.take().await;
    // then
    let text = ninth.err().expect("no slot").to_string();
    assert_eq!(started.elapsed(), SLOT_WAIT);
    assert!(text.contains("no free dial slot within 15 s"), "{text}");
}

#[test]
fn move_to_slow_frees_the_normal_slot() {
    let slots = DialSlots::new(1, 1);
    let slot = slots.take_now();
    slot.move_to_slow();
    assert_eq!(free(&slots), (1, 0));
}

#[test]
fn without_a_slow_slot_the_dial_keeps_its_own() {
    // given: the slow slots are all taken
    let slots = DialSlots::default();
    let dials: Vec<DialSlot> = (0..=SLOW_DIAL_SLOTS).map(|_| slots.take_now()).collect();
    // when
    dials.iter().for_each(DialSlot::move_to_slow);
    // then: the last one stays on its normal slot
    assert_eq!(free(&slots), (DIAL_SLOTS - 1, 0));
}

#[test]
fn second_move_changes_nothing() {
    let slots = DialSlots::new(1, 2);
    let slot = slots.take_now();
    slot.move_to_slow();
    slot.clone().move_to_slow();
    assert_eq!(free(&slots), (1, 1));
}

#[test]
fn last_copy_frees_the_slot() {
    for moved in [false, true] {
        // given
        let slots = DialSlots::new(1, 1);
        let slot = slots.take_now();
        let copy = slot.clone();
        if moved {
            slot.move_to_slow();
        }
        let held = free(&slots);
        // when
        drop(slot);
        // then
        assert_eq!(free(&slots), held, "moved: {moved}");
        drop(copy);
        assert_eq!(free(&slots), (1, 1), "moved: {moved}");
    }
}

#[test]
fn all_slots_fit_the_queue_of_the_server() {
    const SERVER_QUEUE: usize = 16;
    let slots = DialSlots::default();
    assert!(slots.free() + slots.free_slow() < SERVER_QUEUE);
}
