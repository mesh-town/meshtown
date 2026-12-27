//! A phase with a slow punch gives the normal dial slot back; other phases keep it. The clock is paused.

use super::*;
use crate::transport::net_hyper::transport::slots::DialSlots;
use crate::transport::net_hyper::transport::{CONNECT_LIMIT, RELAY_LIMIT, SLOW_PUNCH_LIMIT};
use tokio::time::sleep;
use townjump_dht::HolepunchInfo;

const RANDOM: u64 = 3;
const CONSISTENT: u64 = 2;
const MOMENT: Duration = Duration::from_millis(10);

/// The slots of a node with one normal and one slow slot, and a silent phase of `time` on the normal one. The
/// member answers at once with a NAT of kind `firewall` (`None`: it does not answer).
fn silent_phase(time: Duration, firewall: Option<u64>) -> (DialSlots, DialSlot, Limit) {
    let slots = DialSlots::new(1, 1);
    let slot = slots.take_now();
    let stage = Stage::default();
    if let Some(firewall) = firewall {
        stage.filter()(&HolepunchInfo {
            remote_firewall: firewall,
            local_firewall: CONSISTENT,
            remote_addresses: Vec::new(),
            local_addresses: Vec::new(),
        });
    }
    let limit = Limit::named(time, stage).or_slow_punch(SLOW_PUNCH_LIMIT, slot.clone());
    (slots, slot, limit)
}

/// Free normal and slow slots just before and just after `time`, while the phase runs under `limit`.
async fn free_around(slots: &DialSlots, limit: Limit, time: Duration) -> [(usize, usize); 2] {
    let silent: BoxFuture<'_, NetResult<()>> = Box::pin(std::future::pending());
    let phase = limited(silent, limit);
    let look = async {
        sleep(time - MOMENT).await;
        let before = (slots.free(), slots.free_slow());
        sleep(MOMENT * 2).await;
        [before, (slots.free(), slots.free_slow())]
    };
    tokio::pin!(phase);
    tokio::select! {
        _ = &mut phase => panic!("the phase ended before the look"),
        seen = look => seen,
    }
}

#[tokio::test(start_paused = true)]
async fn slow_punch_gives_its_slot_back_at_the_normal_limit() {
    for time in [RELAY_LIMIT, CONNECT_LIMIT] {
        // given
        let (slots, _slot, limit) = silent_phase(time, Some(RANDOM));
        // when
        let seen = free_around(&slots, limit, time).await;
        // then
        assert_eq!(seen, [(0, 1), (1, 0)]);
    }
}

#[tokio::test(start_paused = true)]
async fn normal_dial_keeps_its_slot() {
    // a lasting pair of NATs, then a silent member; each phase has one more second to run
    for firewall in [Some(CONSISTENT), None] {
        // given
        let (slots, _slot, limit) = silent_phase(RELAY_LIMIT, firewall);
        let silent: BoxFuture<'_, NetResult<()>> = Box::pin(std::future::pending());
        // when
        let res = limited(silent, limit).await;
        // then
        assert!(res.is_err());
        assert_eq!((slots.free(), slots.free_slow()), (0, 1), "{firewall:?}");
    }
}
