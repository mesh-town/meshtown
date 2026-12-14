//! The host's own check of its rows: a new row gets a state, a late result does not mark a new row.

use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;
use tokio::sync::Notify;

use super::*;
use crate::ports_sharing::sites::serve_support::{
    eventually, fake_io, ip, site, Answer, Calls, SITE_IP,
};
use crate::ports_sharing::types::Audience;

async fn listener() -> (TcpListener, u16) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    (l, port)
}

fn first_state(table: &SitesTable) -> SiteState {
    table.sites_with_state()[0].1
}

#[tokio::test]
async fn a_new_row_gets_its_state_and_a_checked_row_is_not_asked_again() {
    // given: a reachable site
    let (_l, port) = listener().await;
    let calls = Calls::default();
    let io = fake_io(&calls, Answer::Ips(vec![ip(SITE_IP)]), port);
    let table = SitesTable::new(vec![site("stand.corp", &[80], Audience::All)]);
    let task = crate::node::output::spawn(run_site_check(table.clone(), io));
    // then: the state becomes ok after one lookup of the stored name
    eventually("state ok", || first_state(&table) == SiteState::Ok).await;
    assert_eq!(calls.lookups(), ["stand.corp"]);
    // when: the list is replaced with the same row and a new one
    table.set_sites(vec![
        site("stand.corp", &[80, 81], Audience::All),
        site("wiki.corp", &[443], Audience::All),
    ]);
    eventually("two rows checked", || {
        table
            .sites_with_state()
            .iter()
            .all(|(_, s)| *s == SiteState::Ok)
    })
    .await;
    // then: only the new row was looked up
    assert_eq!(calls.lookups(), ["stand.corp", "wiki.corp"]);
    task.abort();
}

#[tokio::test]
async fn closed_and_silent_answers_set_their_states() {
    let table = SitesTable::new(vec![site("stand.corp", &[80], Audience::All)]);
    let io = fake_io(&Calls::default(), Answer::Ips(vec![ip("127.0.0.1")]), 1);
    let task = crate::node::output::spawn(run_site_check(table.clone(), io));
    eventually("closed", || first_state(&table) == SiteState::ClosedAddress).await;
    task.abort();
    let table = SitesTable::new(vec![site("stand.corp", &[80], Audience::All)]);
    let io = fake_io(&Calls::default(), Answer::Error, 1);
    let task = crate::node::output::spawn(run_site_check(table.clone(), io));
    eventually("no answer", || first_state(&table) == SiteState::NoAnswer).await;
    task.abort();
}

#[tokio::test]
async fn late_check_does_not_mark_a_new_row() {
    // given: a check whose lookup waits at a gate
    let gate = Arc::new(Notify::new());
    let calls = Calls::default();
    let io = fake_io(&calls, Answer::Gate(gate.clone(), vec![ip("127.0.0.1")]), 1);
    let table = SitesTable::new(vec![site("stand.corp", &[80], Audience::All)]);
    let task = crate::node::output::spawn(run_site_check(table.clone(), io));
    eventually("the lookup started", || calls.lookups().len() == 1).await;
    // when: the owner changes the first port of the row, then the late lookup answers with a closed address
    table.set_sites(vec![site("stand.corp", &[8080], Audience::All)]);
    gate.notify_one();
    tokio::time::sleep(Duration::from_millis(200)).await;
    // then: the new row is not marked by the old result; its own check waits at the gate
    assert_eq!(first_state(&table), SiteState::Unknown);
    gate.notify_one();
    eventually("the new row is checked", || {
        first_state(&table) == SiteState::ClosedAddress
    })
    .await;
    task.abort();
}

#[tokio::test]
async fn removed_row_is_not_looked_up() {
    // given: two unknown rows and a first lookup that waits at a gate
    let gate = Arc::new(Notify::new());
    let calls = Calls::default();
    let io = fake_io(&calls, Answer::Gate(gate.clone(), vec![ip("127.0.0.1")]), 1);
    let table = SitesTable::new(vec![
        site("stand.corp", &[80], Audience::All),
        site("wiki.corp", &[443], Audience::All),
    ]);
    let task = crate::node::output::spawn(run_site_check(table.clone(), io));
    eventually("the first lookup started", || calls.lookups().len() == 1).await;
    // when: the owner stops sharing, then the first lookup answers
    table.set_sites(vec![]);
    gate.notify_one();
    tokio::time::sleep(Duration::from_millis(200)).await;
    // then: the removed second row is never looked up
    assert_eq!(calls.lookups(), ["stand.corp"]);
    task.abort();
}

#[tokio::test]
async fn a_row_removed_while_waiting_for_a_place_is_not_looked_up() {
    // given: all places are taken and one unknown row waits for a place
    let calls = Calls::default();
    let io = fake_io(&calls, Answer::Ips(vec![ip(SITE_IP)]), 1);
    let mut held = Vec::new();
    for _ in 0..crate::ports_sharing::sites::gate::MAX_LOOKUPS {
        held.push(io.gate.take().await);
    }
    let table = SitesTable::new(vec![site("stand.corp", &[80], Audience::All)]);
    let task = crate::node::output::spawn(run_site_check(table.clone(), io));
    tokio::time::sleep(Duration::from_millis(100)).await;
    // when: the owner removes the row, then a place is free
    table.set_sites(vec![]);
    drop(held);
    tokio::time::sleep(Duration::from_millis(200)).await;
    // then: nothing is looked up
    assert!(calls.lookups().is_empty());
    task.abort();
}

#[tokio::test]
async fn a_new_row_with_two_ports_is_checked_on_the_first() {
    let (_l, port) = listener().await;
    let calls = Calls::default();
    let io = fake_io(&calls, Answer::Ips(vec![ip(SITE_IP)]), port);
    let table = SitesTable::new(vec![site("stand.corp", &[80, 81], Audience::All)]);
    let task = crate::node::output::spawn(run_site_check(table.clone(), io));
    eventually("state ok", || first_state(&table) == SiteState::Ok).await;
    let first = std::net::SocketAddr::new(ip(SITE_IP), 80);
    assert_eq!(calls.connects(), [first]);
    task.abort();
}
