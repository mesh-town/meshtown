//! Tests of the names a slot folder lists, read apart from starting the slot.

use serde_json::json;

use super::used_sites_of_slot;
use crate::config::config_file::{parse_net_text, LoadedNetFile};
use crate::ports_sharing::sites::UsedSite;
use crate::transport::net::NodeSecret;

fn host() -> String {
    NodeSecret::from_bytes(&[7; 32]).peer_id().to_string()
}

/// A slot file whose `config` holds `extra` (an object merged beside `ports`).
fn parsed(extra: serde_json::Value) -> LoadedNetFile {
    let mut config = json!({
        "version": 1,
        "ports": {"used_sites": [{"name": "wiki.corp.example", "node": host()}]},
    });
    config
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let text = json!({"rev": 1, "config": config}).to_string();
    LoadedNetFile::Parsed(parse_net_text(&text).expect("the slot file parses"))
}

fn wiki() -> UsedSite {
    UsedSite {
        name: "wiki.corp.example".into(),
        node: NodeSecret::from_bytes(&[7; 32]).peer_id(),
    }
}

#[test]
fn a_readable_folder_lists_its_names() {
    // given: a folder with a key that does not parse
    let file = parsed(json!({"network": {"key": "not a key"}}));
    // when / then: the names are read all the same
    assert_eq!(used_sites_of_slot(&file), Some(vec![wiki()]));
}

#[test]
fn a_folder_without_a_key_lists_its_names() {
    assert_eq!(used_sites_of_slot(&parsed(json!({}))), Some(vec![wiki()]));
}

#[test]
fn a_folder_that_cannot_be_read_says_nothing() {
    for file in [
        LoadedNetFile::Absent,
        LoadedNetFile::Unreadable("denied".into()),
        LoadedNetFile::Invalid("not a document".into()),
    ] {
        assert_eq!(used_sites_of_slot(&file), None);
    }
}
