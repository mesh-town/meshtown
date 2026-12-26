//! Tests of the `log.readers` value kind.

use serde_json::json;

use super::*;
use crate::transport::net::facade::test_support::pid;

#[test]
fn null_is_off() {
    assert_eq!(LogReaders.parse(&json!(null)), Some(None));
    assert_eq!(LogReaders.to_json(&None), None);
    assert_eq!(LogReaders.default_text(&None), "null");
}

#[test]
fn all_and_a_list_are_kept() {
    let list = json!([pid(1).to_string(), pid(3).to_string()]);
    let ids = Some(Audience::Nodes(vec![pid(1), pid(3)]));
    assert_eq!(LogReaders.parse(&json!("all")), Some(Some(Audience::All)));
    assert_eq!(LogReaders.parse(&list), Some(ids.clone()));
    assert_eq!(
        LogReaders.parse(&json!([])),
        Some(Some(Audience::Nodes(vec![])))
    );
    assert_eq!(LogReaders.to_json(&Some(Audience::All)), Some(json!("all")));
    assert_eq!(LogReaders.to_json(&ids), Some(list));
}

#[test]
fn a_bad_value_is_refused() {
    let id = pid(1).to_string();
    let too_many = json!(vec![id.clone(); 65]);
    let bad = [
        json!(true),
        json!("ALL"),
        json!({}),
        json!([id, "nope"]),
        too_many,
    ];
    for v in bad {
        assert_eq!(LogReaders.parse(&v), None, "{v}");
    }
}
