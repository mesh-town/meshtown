//! The repeat of a failed dial: on the actor with a paused clock, and the bare bookkeeping.

use super::super::test_support::{next, probe, FloodNode, Rig, TOPIC};
use super::super::topic::TopicCmd;
use super::super::topic_tests::open;
use super::*;
use crate::transport::net::contract::{pid, SEED_A, SEED_C};
use crate::transport::net::error::NetError;
use crate::transport::net::{Swarm, SwarmEvent};
use tokio::sync::mpsc::error::TryRecvError;

const WAIT: Duration = Duration::from_secs(30);

fn tuning() -> super::super::Tuning {
    super::super::Tuning::default()
}

/// Node A in the topic, and a call to C that it cannot reach: C is not on the network.
async fn lost_dial(rig: &Rig) -> (FloodNode, Swarm) {
    let a = rig.node_with(SEED_A, tuning());
    let swarm = open(&a, &[]).await;
    swarm.membership.join(&[pid(SEED_C)]).await.expect("join");
    sleep(Duration::from_secs(1)).await;
    assert_eq!(probe(&a, TOPIC).await.dials, 1);
    (a, swarm)
}

/// C comes to the network; A learns its address.
async fn arrives(rig: &Rig, a: &FloodNode) -> (FloodNode, Swarm) {
    let c = rig.node_with(SEED_C, tuning());
    a.stack.add_hints(c.stack.invite_addrs()[0].clone());
    let swarm = open(&c, &[]).await;
    (c, swarm)
}

#[tokio::test(start_paused = true)]
async fn a_lost_dial_is_repeated_once() {
    let rig = Rig::new();
    let (a, _swarm) = lost_dial(&rig).await;
    sleep(WAIT - Duration::from_secs(2)).await;
    assert_eq!(probe(&a, TOPIC).await.dials, 1, "too early");
    sleep(Duration::from_secs(2)).await;
    assert_eq!(probe(&a, TOPIC).await.dials, 2);
    sleep(3 * WAIT).await;
    assert_eq!(probe(&a, TOPIC).await.dials, 2, "a second repeat");
}

#[tokio::test(start_paused = true)]
async fn the_repeat_links_a_node_that_came() {
    let rig = Rig::new();
    let (a, _swarm) = lost_dial(&rig).await;
    let (_c, _their) = arrives(&rig, &a).await;
    sleep(WAIT).await;
    let p = probe(&a, TOPIC).await;
    assert_eq!((p.links, p.dials), (1, 2));
}

#[tokio::test(start_paused = true)]
async fn a_lost_dial_after_a_link_is_repeated_again() {
    let rig = Rig::new();
    let (a, swarm) = lost_dial(&rig).await;
    let (c, their) = arrives(&rig, &a).await;
    sleep(WAIT).await;
    assert_eq!(probe(&a, TOPIC).await.links, 1);
    drop(their);
    c.stack.close().await;
    sleep(WAIT).await;
    let gone = probe(&a, TOPIC).await;
    assert_eq!((gone.links, gone.dials), (0, 2));
    swarm.membership.join(&[pid(SEED_C)]).await.expect("join");
    sleep(WAIT - Duration::from_secs(2)).await;
    assert_eq!(probe(&a, TOPIC).await.dials, 3, "too early");
    sleep(Duration::from_secs(4)).await;
    assert_eq!(probe(&a, TOPIC).await.dials, 4);
}

#[tokio::test(start_paused = true)]
async fn a_repeat_is_skipped_when_the_link_is_up() {
    let rig = Rig::new();
    let (a, _swarm) = lost_dial(&rig).await;
    let c = rig.node_with(SEED_C, tuning());
    c.stack.add_hints(a.stack.invite_addrs()[0].clone());
    let _their = open(&c, &[pid(SEED_A)]).await;
    sleep(2 * WAIT).await;
    let p = probe(&a, TOPIC).await;
    assert_eq!((p.links, p.dials), (1, 1));
}

/// Sends the actor of `a` a command as its own tasks do.
async fn tell(a: &FloodNode, cmd: TopicCmd) {
    let actor = a.sync.shared.topic(&TOPIC).expect("the topic is open");
    actor.send(cmd).await.expect("the actor is alive");
    sleep(Duration::from_millis(1)).await;
}

fn failed(err: NetError) -> TopicCmd {
    let peer = pid(SEED_C);
    TopicCmd::DialFailed { peer, err }
}

#[tokio::test(start_paused = true)]
async fn no_repeat_after_the_stack_closed() {
    let rig = Rig::new();
    let a = rig.node_with(SEED_A, tuning());
    let mut swarm = open(&a, &[]).await;
    let actor = a.sync.shared.topic(&TOPIC).expect("the topic is open");
    tell(&a, failed(NetError::Closed)).await;
    sleep(2 * WAIT).await;
    assert!(actor.is_closed(), "the actor lives");
    next(&mut swarm.events, |e| matches!(e, SwarmEvent::Closed(_))).await;
}

#[tokio::test(start_paused = true)]
async fn no_repeat_is_asked_for_a_linked_peer() {
    let rig = Rig::new();
    let (a, _swarm) = lost_dial(&rig).await;
    let (_c, _their) = arrives(&rig, &a).await;
    sleep(WAIT).await;
    tell(&a, failed(NetError::Timeout)).await;
    sleep(2 * WAIT).await;
    assert_eq!(probe(&a, TOPIC).await.dials, 2);
}

/// The next command of `redial` within two waits.
async fn asked(rx: &mut mpsc::Receiver<TopicCmd>) -> bool {
    sleep(2 * WAIT).await;
    match rx.try_recv() {
        Ok(TopicCmd::Redial { peer }) => peer == pid(SEED_C),
        Err(TryRecvError::Empty) => false,
        _ => panic!("not a redial"),
    }
}

#[tokio::test(start_paused = true)]
async fn a_link_gives_a_new_repeat() {
    let (tx, mut rx) = mpsc::channel(4);
    let mut redial = Redial::new(WAIT, tx);
    redial.failed(pid(SEED_C));
    assert!(asked(&mut rx).await);
    redial.failed(pid(SEED_C));
    assert!(!asked(&mut rx).await);
    redial.linked(pid(SEED_C));
    redial.failed(pid(SEED_C));
    assert!(asked(&mut rx).await);
}
