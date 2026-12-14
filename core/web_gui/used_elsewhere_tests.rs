//! `used_elsewhere_of`: the site names other slots enable, each with the name of its network.

use super::*;
use crate::members::network_key::format_managed_key;
use crate::members::words::generate_tail;
use crate::ports_sharing::sites::UsedSite;
use crate::transport::net::NodeSecret;
use crate::web_gui::test_host::{config_with_key, slot_handle, SnapNode};

const A: &str = "ab2c3d";
const B: &str = "bc3d4e";
const C: &str = "cd4e5f";

mod two_slots_with_keys {
    use super::*;

    #[test]
    fn lists_the_names_of_the_other_slot_under_its_label() {
        // given: the slot B uses `stand`
        let slots = vec![
            slot(A, Some(&key("home")), &[]),
            slot(B, Some(&key("work")), &["stand"]),
        ];
        // when
        let got = used_elsewhere_of(slots, &id(A));
        // then
        assert_eq!(got, vec![used("stand", "work")]);
    }

    #[test]
    fn skips_the_names_of_the_slot_that_is_excepted() {
        // given
        let slots = vec![
            slot(A, Some(&key("home")), &["stand"]),
            slot(B, Some(&key("work")), &[]),
        ];
        // when
        let got = used_elsewhere_of(slots, &id(A));
        // then
        assert!(got.is_empty(), "got {got:?}");
    }

    #[test]
    fn lists_every_name_of_every_other_slot() {
        // given
        let slots = vec![
            slot(A, Some(&key("home")), &["mine"]),
            slot(B, Some(&key("work")), &["stand", "nas"]),
            slot(C, Some(&key("play")), &["wiki"]),
        ];
        // when
        let got = used_elsewhere_of(slots, &id(A));
        // then
        let expected = vec![
            used("stand", "work"),
            used("nas", "work"),
            used("wiki", "play"),
        ];
        assert_eq!(got, expected);
    }
}

mod a_slot_without_a_key {
    use super::*;

    #[test]
    fn counts_and_goes_by_the_id_of_the_slot() {
        // given: B has no network yet, its file lists `stand`
        let slots = vec![slot(A, Some(&key("home")), &[]), slot(B, None, &["stand"])];
        // when
        let got = used_elsewhere_of(slots, &id(A));
        // then
        assert_eq!(got, vec![used("stand", B)]);
    }
}

fn id(text: &str) -> NetSlotId {
    NetSlotId::parse(text).expect("a valid slot id")
}

fn key(label: &str) -> String {
    let creator = NodeSecret::from_bytes(&[7; 32]).peer_id();
    format_managed_key(Some(label), &generate_tail().unwrap(), &creator)
}

fn used(name: &str, net: &str) -> UsedElsewhere {
    UsedElsewhere {
        name: name.to_string(),
        net: net.to_string(),
    }
}

/// A slot working with `key` (if any) whose settings use the given site names.
fn slot(slot_id: &str, key: Option<&str>, names: &[&str]) -> SlotHandle {
    let node = NodeSecret::from_bytes(&[5u8; 32]).peer_id();
    let mut state = config_with_key(key);
    state.file_settings.net.ports_used_sites = names
        .iter()
        .map(|name| UsedSite {
            name: name.to_string(),
            node,
        })
        .collect();
    slot_handle(slot_id, SnapNode::new(Default::default()), state)
}
