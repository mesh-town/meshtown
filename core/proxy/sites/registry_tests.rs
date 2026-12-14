//! Tests of the lists of used names: which host a name belongs to, what a list change keeps, and what leaving
//! a network does.

use super::{UsedHit, UsedSites};
use crate::config::config_file::NetSlotId;
use crate::ports_sharing::sites::UsedSite;
use crate::ports_sharing::PortReach;
use crate::proxy::socks5::Target;
use crate::transport::net::facade::test_support::pid;

fn used(name: &str, host: u8) -> UsedSite {
    UsedSite {
        name: name.to_string(),
        node: pid(host),
    }
}

fn slot(text: &str) -> NetSlotId {
    NetSlotId::parse(text).expect("a valid slot")
}

fn domain(text: &str) -> Target {
    Target::Domain(text.to_string())
}

#[test]
fn name_is_matched_without_case_and_final_dot() {
    // given
    let sites = UsedSites::default();
    sites.set(&NetSlotId::main(), &[used("stand.example", 2)]);

    // when
    let hits: Vec<_> = ["stand.example", "STAND.Example", "stand.example."]
        .iter()
        .map(|text| sites.hit(&domain(text)))
        .collect();

    // then
    let want = UsedHit::Host {
        net: NetSlotId::main(),
        name: "stand.example".to_string(),
        host: pid(2),
    };
    assert_eq!(
        hits,
        vec![Some(want.clone()), Some(want.clone()), Some(want)]
    );
}

/// DNS skips an empty label, so a name with extra dots asks for the same host.
#[test]
fn name_with_empty_labels_is_matched_like_dns_reads_it() {
    // given
    let sites = UsedSites::default();
    sites.set(&NetSlotId::main(), &[used("stand.example", 2)]);
    let want = UsedHit::Host {
        net: NetSlotId::main(),
        name: "stand.example".to_string(),
        host: pid(2),
    };

    for text in [
        "stand.example..",
        "STAND.example...",
        ".stand.example",
        "stand..example",
    ] {
        // when
        let hit = sites.hit(&domain(text));

        // then
        assert_eq!(hit.as_ref(), Some(&want), "{text}");
    }
    for text in [".", "..", ""] {
        assert_eq!(sites.hit(&domain(text)), None, "{text:?}");
    }
}

#[test]
fn another_name_and_an_address_do_not_match() {
    // given
    let sites = UsedSites::default();
    sites.set(&NetSlotId::main(), &[used("stand.example", 2)]);

    // when
    let other = sites.hit(&domain("other.example"));
    let below = sites.hit(&domain("www.stand.example"));
    let address = sites.hit(&Target::Ip("10.20.30.40".parse().unwrap()));

    // then
    assert_eq!((other, below, address), (None, None, None));
}

#[test]
fn same_name_in_two_networks_is_a_conflict() {
    // given
    let sites = UsedSites::default();
    sites.set(&NetSlotId::main(), &[used("stand.example", 2)]);
    sites.set(&slot("abcdef"), &[used("stand.example", 5)]);

    // when
    let hit = sites.hit(&domain("stand.example"));

    // then
    let conflict = UsedHit::Conflict {
        name: "stand.example".to_string(),
    };
    assert_eq!(hit, Some(conflict));
}

#[test]
fn names_of_all_networks_are_listed_once() {
    // given
    let sites = UsedSites::default();
    sites.set(
        &NetSlotId::main(),
        &[used("b.example", 2), used("a.example", 2)],
    );
    sites.set(&slot("abcdef"), &[used("a.example", 5)]);

    // when
    let names = sites.names();

    // then
    assert_eq!(names, vec!["a.example", "b.example"]);
}

#[test]
fn last_error_is_kept_by_an_unrelated_edit_and_cleared_by_success() {
    // given: a refusal is noted on one row
    let sites = UsedSites::default();
    let main = NetSlotId::main();
    sites.set(&main, &[used("a.example", 2)]);
    sites.note(&main, "a.example", pid(2), Some(PortReach::NoService));

    // when: an edit adds a row and keeps the first one
    sites.set(&main, &[used("a.example", 2), used("b.example", 2)]);

    // then: the first row keeps its refusal, the new row has none
    let errors: Vec<_> = sites.rows(&main).iter().map(|r| r.last_error).collect();
    assert_eq!(errors, vec![Some(PortReach::NoService), None]);

    // when: a connection opens
    sites.note(&main, "a.example", pid(2), None);

    // then: the refusal is gone
    assert_eq!(sites.rows(&main)[0].last_error, None);
}

#[test]
fn a_row_with_another_host_loses_its_refusal() {
    // given
    let sites = UsedSites::default();
    let main = NetSlotId::main();
    sites.set(&main, &[used("a.example", 2)]);
    sites.note(&main, "a.example", pid(2), Some(PortReach::Offline));

    // when: the same name now belongs to another host
    sites.set(&main, &[used("a.example", 5)]);

    // then
    assert_eq!(sites.rows(&main)[0].last_error, None);
}

#[test]
fn note_of_a_row_that_is_gone_changes_nothing() {
    // given
    let sites = UsedSites::default();
    let main = NetSlotId::main();
    sites.set(&main, &[used("a.example", 2)]);

    // when: a late refusal names a removed row and a row with another host
    sites.note(&main, "gone.example", pid(2), Some(PortReach::Failed));
    sites.note(&main, "a.example", pid(5), Some(PortReach::Failed));

    // then
    assert_eq!(sites.rows(&main)[0].last_error, None);
}

#[test]
fn an_empty_list_removes_the_names_of_the_network() {
    // given
    let sites = UsedSites::default();
    let main = NetSlotId::main();
    sites.set(&main, &[used("a.example", 2)]);

    // when
    sites.set(&main, &[]);

    // then
    assert_eq!(sites.hit(&domain("a.example")), None);
    assert!(sites.rows(&main).is_empty());
}

#[test]
fn a_network_that_left_gets_no_list_back() {
    // given
    let sites = UsedSites::default();
    let main = NetSlotId::main();
    sites.set(&main, &[used("a.example", 2)]);

    // when: the network leaves, then a late writer sets its list
    sites.leave(&main);
    sites.set(&main, &[used("a.example", 2)]);

    // then
    assert_eq!(sites.hit(&domain("a.example")), None);
    assert!(sites.names().is_empty());
}
