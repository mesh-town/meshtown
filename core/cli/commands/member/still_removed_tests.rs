use serde_json::json;

use super::*;

fn unexclude() -> MemberCmd {
    MemberCmd::Unexclude { member: "x".into() }
}

/// The list of `me` with the admin `wren` and the member `pc` in the given state.
fn list(status: &str, excluded: Value) -> Value {
    json!({
        "me": "aa00",
        "members": [
            {"id": "aa", "id_full": "aa00", "name": "office", "status": "member", "excluded": null},
            {"id": "bb", "id_full": "bb00", "name": "wren", "status": "member", "excluded": null},
            {"id": "cc", "id_full": "cc00", "name": "pc", "status": status, "excluded": excluded},
        ]
    })
}

fn removed_by(by: &str) -> Value {
    list("excluded", json!({"how": "removed", "by": by}))
}

#[test]
fn removed_by_another_admin_names_the_admin_and_the_command() {
    let text = still_removed(&unexclude(), &removed_by("bb00"), "cc00").expect("still removed");
    let start =
        "pc (cc) is still removed from the town. Another admin removed it: wren (bb). To accept";
    assert!(text.starts_with(start), "{text}");
    assert!(text.ends_with("member admit cc`."), "{text}");
}

#[test]
fn an_admin_out_of_the_list_is_named_by_id() {
    let text = still_removed(&unexclude(), &removed_by("dd00"), "cc00").expect("still removed");
    assert!(text.contains("Another admin removed it: dd00."), "{text}");
}

#[test]
fn an_own_removal_does_not_name_another_admin() {
    let text = still_removed(&unexclude(), &removed_by("aa00"), "cc00").expect("still removed");
    assert!(!text.contains("Another admin"), "{text}");
    assert!(text.contains("member admit cc"), "{text}");
}

#[test]
fn a_member_that_is_in_or_left_is_not_still_removed() {
    let member = list("member", Value::Null);
    assert_eq!(still_removed(&unexclude(), &member, "cc00"), None);
    let left = list("excluded", json!({"how": "left", "by": "cc00"}));
    assert_eq!(still_removed(&unexclude(), &left, "cc00"), None);
    assert_eq!(still_removed(&unexclude(), &member, "ee00"), None);
}

#[test]
fn other_commands_do_not_look_at_the_removal() {
    let block = MemberCmd::Block { member: "x".into() };
    assert_eq!(still_removed(&block, &removed_by("bb00"), "cc00"), None);
}
