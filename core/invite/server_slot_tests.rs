//! When a request takes a place of the invite server: only after its check, and one place per newcomer node.

use super::*;
use crate::invite::server_slots::Slot;

/// Takes every place of the server.
pub(super) fn take_all_slots(server: &InviteServer) -> Vec<Slot> {
    let take = |_| server.slots.for_hold().expect("the place is free");
    (0..MAX_REDEEMS).map(take).collect()
}

#[tokio::test]
async fn silent_client_does_not_hold_a_redeem_slot() {
    // given: more connections than places, none of them sends a request
    let fx = setup(Opts::default());
    let mut silent = Vec::new();
    for _ in 0..=MAX_REDEEMS {
        silent.push(fx.when_client_connects().await);
    }
    sleep(HOLD).await;
    // when: a valid request arrives
    let session = fx.when_client_connects().await;
    let reply = session.when_asks(&valid_frame()).await;
    // then: it is served (the list is empty)
    assert_refused(reply, RedeemCode::NotReady);
}

#[tokio::test]
async fn request_without_proof_takes_no_slot() {
    // given: all places are taken
    let fx = setup(Opts {
        slots_full: true,
        ..Opts::default()
    });
    let session = fx.when_client_connects().await;
    // when: a frame signed for another connection arrives
    let frame = owner_frame(&secret(7), &InviteSecret::from_bytes([7; 32]), pid(3));
    let reply = session.when_asks(&frame).await;
    // then
    assert_refused(reply, RedeemCode::BadRequest);
}

#[tokio::test]
async fn one_node_holds_one_redeem_slot() {
    // given: the client node holds a place, other places are free
    let fx = setup(Opts::default());
    let _held = fx.server.slots.for_newcomer(pid(1)).expect("free");
    // when
    let session = fx.when_client_connects().await;
    let reply = session.when_asks(&valid_frame()).await;
    // then
    assert_refused(reply, RedeemCode::Busy);
    assert_eq!(fx.slots_free(), MAX_REDEEMS - 1);
}

#[tokio::test]
async fn the_node_can_ask_again_after_the_answer() {
    let fx = setup(Opts::default());
    for _ in 0..2 {
        let session = fx.when_client_connects().await;
        let reply = session.when_asks(&valid_frame()).await;
        assert_refused(reply, RedeemCode::NotReady);
    }
    assert_eq!(fx.slots_free(), MAX_REDEEMS);
}

#[tokio::test]
async fn a_dropped_slot_frees_the_place_and_the_node() {
    let fx = setup(Opts::default());
    let slots = &fx.server.slots;
    let held = slots.for_newcomer(pid(1));
    assert!(held.is_some());
    // A refusal does not remove the mark of the first request.
    assert!(slots.for_newcomer(pid(1)).is_none());
    assert!(slots.for_newcomer(pid(1)).is_none());
    drop(held);
    assert!(slots.for_newcomer(pid(1)).is_some());
    assert_eq!(fx.slots_free(), MAX_REDEEMS);
}

#[tokio::test]
async fn a_request_holds_its_place_until_the_answer() {
    // given: the answer waits for the list, which does not come
    let fx = setup(Opts {
        access: AccessView::pending(),
        ..Opts::default()
    });
    let first = fx.when_client_connects().await;
    let second = fx.when_client_connects().await;
    let meanwhile = async {
        sleep(HOLD).await;
        assert_eq!(fx.slots_free(), MAX_REDEEMS - 1);
        let reply = second.when_asks(&valid_frame()).await;
        assert_refused(reply, RedeemCode::Busy);
    };
    // when
    let frame = valid_frame();
    let (reply, ()) = tokio::join!(first.when_asks(&frame), meanwhile);
    // then
    assert_refused(reply, RedeemCode::NotReady);
    assert_eq!(fx.slots_free(), MAX_REDEEMS);
}
