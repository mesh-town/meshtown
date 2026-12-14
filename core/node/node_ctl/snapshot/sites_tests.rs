//! `ports.network_sites`: which site records reach the page, and how the used names are laid over them.

use std::collections::{HashMap, HashSet};

use super::*;
use crate::ports_sharing::sites::SiteRecord;
use crate::ports_sharing::{Audience, PortReach, UsedSite};
use crate::transport::net::NodeSecret;

fn peer(n: u8) -> PeerId {
    NodeSecret::from_bytes(&[n; 32]).peer_id()
}

fn record(ports: &[u16], audience: Audience) -> Option<SiteRecord> {
    Some(SiteRecord {
        v: 1,
        ports: ports.to_vec(),
        audience,
    })
}

fn view(author: PeerId, name: &str, record: Option<SiteRecord>) -> SiteView {
    SiteView {
        author,
        name: name.to_string(),
        record,
    }
}

fn used(name: &str, node: PeerId, last_error: Option<PortReach>) -> UsedRow {
    UsedRow {
        site: UsedSite {
            name: name.to_string(),
            node,
        },
        last_error,
    }
}

/// The members `ids` are on the network; each has the name `node-<n>`.
fn members(ids: &[u8]) -> (HashMap<PeerId, String>, HashSet<PeerId>) {
    let names = ids
        .iter()
        .map(|n| (peer(*n), format!("node-{n}")))
        .collect();
    (names, ids.iter().map(|n| peer(*n)).collect())
}

mod the_rows_built_from_the_document {
    use super::*;

    #[test]
    fn record_open_to_all_is_listed_with_its_ports() {
        // given: node 2 shares `stand` with everyone
        let (names, online) = members(&[1, 2]);
        let views = [view(peer(2), "stand", record(&[80, 443], Audience::All))];
        // when
        let rows = build_network_sites(&views, peer(1), &names, &online);
        // then
        let expected = NetSite {
            node: peer(2).to_string(),
            node_name: Some("node-2".to_string()),
            online: true,
            name: "stand".to_string(),
            ports: vec![80, 443],
            shared: true,
            used: false,
            last_error: None,
        };
        assert_eq!(rows, vec![expected]);
    }

    #[test]
    fn record_listing_this_node_is_shown() {
        // given
        let (names, online) = members(&[1, 2]);
        let audience = Audience::Nodes(vec![peer(1)]);
        let views = [view(peer(2), "stand", record(&[80], audience))];
        // when
        let rows = build_network_sites(&views, peer(1), &names, &online);
        // then
        assert_eq!(rows.len(), 1, "rows: {rows:?}");
    }

    #[test]
    fn record_not_open_to_me_is_not_shown() {
        // given: node 2 shares `stand` with node 3 only
        let (names, online) = members(&[1, 2, 3]);
        let audience = Audience::Nodes(vec![peer(3)]);
        let views = [view(peer(2), "stand", record(&[80], audience))];
        // when
        let rows = build_network_sites(&views, peer(1), &names, &online);
        // then
        assert!(rows.is_empty(), "rows: {rows:?}");
    }

    #[test]
    fn own_record_is_not_listed() {
        // given
        let (names, online) = members(&[1, 2]);
        let views = [view(peer(1), "mine", record(&[80], Audience::All))];
        // when
        let rows = build_network_sites(&views, peer(1), &names, &online);
        // then
        assert!(rows.is_empty(), "rows: {rows:?}");
    }

    #[test]
    fn record_of_a_node_outside_the_network_is_not_shown() {
        // given: node 9 wrote a record and is not a member
        let (names, online) = members(&[1, 2]);
        let views = [view(peer(9), "stand", record(&[80], Audience::All))];
        // when
        let rows = build_network_sites(&views, peer(1), &names, &online);
        // then
        assert!(rows.is_empty(), "rows: {rows:?}");
    }

    #[test]
    fn unreadable_record_is_not_shown() {
        // given
        let (names, online) = members(&[1, 2]);
        let views = [view(peer(2), "stand", None)];
        // when
        let rows = build_network_sites(&views, peer(1), &names, &online);
        // then
        assert!(rows.is_empty(), "rows: {rows:?}");
    }
}

mod the_used_names_laid_over_the_rows {
    use super::*;

    fn shared_rows() -> Vec<NetSite> {
        let (names, online) = members(&[1, 2, 3]);
        let views = [
            view(peer(2), "stand", record(&[80], Audience::All)),
            view(peer(3), "stand", record(&[8080], Audience::All)),
        ];
        build_network_sites(&views, peer(1), &names, &online)
    }

    #[test]
    fn used_name_with_a_record_is_marked_and_keeps_its_ports() {
        // given
        let (names, online) = members(&[1, 2, 3]);
        let mut rows = shared_rows();
        // when: the name is used at node 2
        overlay_network_sites(&mut rows, &[used("stand", peer(2), None)], &names, &online);
        // then: only the row of node 2 is used
        let flags: Vec<_> = rows
            .iter()
            .map(|r| (r.node_name.clone().unwrap(), r.used))
            .collect();
        assert_eq!(
            flags,
            vec![("node-2".to_string(), true), ("node-3".to_string(), false)]
        );
        assert_eq!(rows[0].ports, vec![80]);
        assert!(rows[0].shared);
    }

    #[test]
    fn used_name_without_a_record_is_listed_as_not_shared() {
        // given: node 2 no longer shares `old`
        let (names, online) = members(&[1, 2, 3]);
        let mut rows = shared_rows();
        // when
        overlay_network_sites(&mut rows, &[used("old", peer(2), None)], &names, &online);
        // then
        let row = rows.last().expect("a row was added");
        assert_eq!(rows.len(), 3, "rows: {rows:?}");
        assert_eq!(
            (row.name.as_str(), row.shared, row.used),
            ("old", false, true)
        );
        assert!(row.ports.is_empty());
        assert_eq!(row.node_name.as_deref(), Some("node-2"));
        assert!(row.online);
    }

    #[test]
    fn used_name_of_a_node_that_left_is_listed_as_offline() {
        // given: node 9 is not a member
        let (names, online) = members(&[1, 2]);
        let mut rows = Vec::new();
        // when
        overlay_network_sites(&mut rows, &[used("old", peer(9), None)], &names, &online);
        // then
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].online);
        assert_eq!(rows[0].node_name, None);
    }

    #[test]
    fn last_error_is_carried_to_the_row() {
        // given
        let (names, online) = members(&[1, 2, 3]);
        let mut rows = shared_rows();
        let refused = Some(PortReach::NotOpened);
        // when
        overlay_network_sites(
            &mut rows,
            &[used("stand", peer(3), refused)],
            &names,
            &online,
        );
        // then
        assert_eq!(rows[0].last_error, None);
        assert_eq!(rows[1].last_error, refused);
    }

    #[test]
    fn nothing_used_leaves_the_rows_alone() {
        // given
        let (names, online) = members(&[1, 2, 3]);
        let mut rows = shared_rows();
        let before = rows.clone();
        // when
        overlay_network_sites(&mut rows, &[], &names, &online);
        // then
        assert_eq!(rows, before);
    }
}
