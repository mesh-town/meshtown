//! Tests of the table of our own sites.

use std::time::Duration;

use super::*;

fn site(name: &str, ports: &[u16]) -> Site {
    Site {
        name: name.into(),
        ports: ports.to_vec(),
        audience: Audience::All,
    }
}

#[test]
fn new_rows_are_unknown() {
    let t = SitesTable::new(vec![site("a", &[80]), site("b", &[443, 80])]);
    let rows = t.sites_with_state();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|(_, s)| *s == SiteState::Unknown));
}

#[test]
fn audience_is_found_by_name_and_port() {
    let mut nodes = site("b", &[443]);
    nodes.audience = Audience::Nodes(vec![]);
    let t = SitesTable::new(vec![site("a", &[80, 81]), nodes]);
    assert_eq!(t.audience_of("a", 81), Some(Audience::All));
    assert_eq!(t.audience_of("b", 443), Some(Audience::Nodes(vec![])));
    assert_eq!(t.audience_of("a", 443), None);
    assert_eq!(t.audience_of("c", 80), None);
}

#[test]
fn state_is_kept_for_the_same_name_and_first_port() {
    let t = SitesTable::new(vec![site("a", &[80])]);
    t.set_state("a", 80, SiteState::Ok);
    t.set_sites(vec![site("a", &[80, 81])]);
    assert_eq!(t.sites_with_state()[0].1, SiteState::Ok);
}

#[test]
fn state_is_dropped_for_another_first_port_or_name() {
    let t = SitesTable::new(vec![site("a", &[80])]);
    t.set_state("a", 80, SiteState::Ok);
    t.set_sites(vec![site("a", &[81, 80])]);
    assert_eq!(t.sites_with_state()[0].1, SiteState::Unknown);
    t.set_state("a", 81, SiteState::NoAnswer);
    t.set_sites(vec![site("b", &[81])]);
    assert_eq!(t.sites_with_state()[0].1, SiteState::Unknown);
}

#[test]
fn late_state_does_not_mark_a_new_target() {
    let t = SitesTable::new(vec![site("a", &[80])]);
    t.set_sites(vec![site("a", &[81])]);
    t.set_state("a", 80, SiteState::Ok);
    assert_eq!(t.sites_with_state()[0].1, SiteState::Unknown);
}

#[tokio::test]
async fn replacement_wakes_the_signal_and_counts() {
    let t = SitesTable::new(vec![]);
    let mut rx = t.subscribe();
    let changed = t.changed_signal();
    t.set_sites(vec![site("a", &[80])]);
    rx.changed().await.unwrap();
    assert_eq!(*rx.borrow(), 1);
    tokio::time::timeout(Duration::from_secs(1), changed.notified())
        .await
        .unwrap();
    t.set_state("a", 80, SiteState::Ok);
    assert!(
        tokio::time::timeout(Duration::from_millis(50), changed.notified())
            .await
            .is_err()
    );
}
