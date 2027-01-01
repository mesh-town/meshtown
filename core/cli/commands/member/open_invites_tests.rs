use serde_json::{json, Value};

use super::*;

const TAIL: &str = " Anna can come back with a pending invite. Revoke the invites that Anna may have: open the Mesh Town page, the Members tab, \"Pending invites\".";

fn reply(notes: &[Option<&str>]) -> Value {
    let invites: Vec<Value> = notes.iter().map(|n| json!({"for_whom": n})).collect();
    json!({ "invites": invites })
}

fn line(notes: &[Option<&str>]) -> String {
    open_line(&reply(notes), "Anna").expect("a line")
}

#[test]
fn no_invites_give_no_line() {
    assert_eq!(open_line(&reply(&[]), "Anna"), None);
}

#[test]
fn one_invite_with_and_without_a_note() {
    assert_eq!(
        line(&[Some("Max")]),
        format!("One pending invite still works: \"Max\".{TAIL}")
    );
    assert_eq!(
        line(&[None]),
        format!("One pending invite still works.{TAIL}")
    );
}

#[test]
fn notes_are_named_up_to_three_and_the_rest_counted() {
    assert_eq!(
        line(&[Some("Anna"), None, Some("Max")]),
        format!("3 pending invites still work: \"Anna\", \"Max\" and 1 more.{TAIL}")
    );
    let five = [Some("a"), Some("b"), Some("c"), Some("d"), None];
    assert_eq!(
        line(&five),
        format!("5 pending invites still work: \"a\", \"b\", \"c\" and 2 more.{TAIL}")
    );
}

#[test]
fn invites_without_notes_are_only_counted() {
    assert_eq!(
        line(&[None, None, None]),
        format!("3 pending invites still work.{TAIL}")
    );
}

#[test]
fn control_characters_in_a_note_are_removed() {
    let text = line(&[Some("a\u{1b}[2J\nb")]);
    assert!(!text.chars().any(char::is_control), "{text:?}");
    assert!(text.contains("\"a?[2J?b\""), "{text}");
}

#[test]
fn a_failed_read_says_where_to_look() {
    assert_eq!(
        failed_line("the node is busy.", "Anna"),
        "Mesh Town could not read the pending invites: the node is busy. Anna can come back with a pending invite. Look at \"Pending invites\" on the Members tab of the Mesh Town page."
    );
}
