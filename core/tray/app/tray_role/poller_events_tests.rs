//! Tests of the event detector (`poller_events.rs`): a lost exit, a long offline, a newer release.

use super::*;

use serde_json::json;

const T0_SECS: u64 = 1000;

fn at(secs: u64) -> Instant {
    static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *BASE.get_or_init(Instant::now) + Duration::from_secs(secs)
}

fn snap(v: serde_json::Value) -> TraySnapshot {
    TraySnapshot::from_value(&v)
}

fn exits(online: bool) -> TraySnapshot {
    snap(json!({
        "node": {"status": "online", "version": "0.3.5"},
        "route": {"exits": [{"name": "Berlin", "online": online}]},
    }))
}

fn node(status: &str) -> TraySnapshot {
    snap(json!({"node": {"status": status}}))
}

fn offline_with_peers(peers: serde_json::Value) -> TraySnapshot {
    snap(json!({"node": {"status": "offline"}, "peers": peers}))
}

fn offline_with_member() -> TraySnapshot {
    offline_with_peers(json!([{"self": true}, {"name": "Other"}]))
}

fn with_peer_version(own: &str, peer: &str) -> TraySnapshot {
    snap(json!({
        "node": {"status": "online", "version": own},
        "peers": [{"self": true, "version": own}, {"version": peer}],
    }))
}

fn titles(notices: &[Notice]) -> Vec<String> {
    notices.iter().map(|n| n.title.to_string()).collect()
}

#[test]
fn exit_lost_after_two_polls() {
    let mut d = EventDetector::default();
    assert!(d.observe(&exits(true), at(0)).is_empty());
    assert!(d.observe(&exits(false), at(10)).is_empty());

    let out = d.observe(&exits(false), at(20));

    assert_eq!(titles(&out), ["Exit offline"]);
    assert_eq!(
        out[0].body,
        "Berlin can't be reached. Sites open directly and see where you really are."
    );
    assert!(
        d.observe(&exits(false), at(30)).is_empty(),
        "once per transition"
    );
}

#[test]
fn exit_single_blip_silent() {
    let mut d = EventDetector::default();
    d.observe(&exits(true), at(0));
    d.observe(&exits(false), at(10));
    assert!(d.observe(&exits(true), at(20)).is_empty());
    assert!(
        d.observe(&exits(false), at(30)).is_empty(),
        "the count restarted"
    );
}

#[test]
fn exit_back_after_lost() {
    let mut d = EventDetector::default();
    d.observe(&exits(true), at(0));
    d.observe(&exits(false), at(10));
    d.observe(&exits(false), at(20));

    let out = d.observe(&exits(true), at(30));

    assert_eq!(titles(&out), ["Exit is back"]);
    assert_eq!(out[0].body, "Berlin can be reached again.");
    assert!(d.observe(&exits(true), at(40)).is_empty());
}

#[test]
fn exit_never_online_silent() {
    let mut d = EventDetector::default();
    for i in 0..5 {
        assert!(d.observe(&exits(false), at(i * 10)).is_empty());
    }
}

#[test]
fn no_exits_chosen_silent() {
    let mut d = EventDetector::default();
    for i in 0..5 {
        assert!(d.observe(&node("online"), at(i * 10)).is_empty());
    }
}

#[test]
fn offline_five_minutes_once() {
    let mut d = EventDetector::default();
    assert!(d.observe(&offline_with_member(), at(T0_SECS)).is_empty());
    assert!(d
        .observe(&offline_with_member(), at(T0_SECS + 299))
        .is_empty());

    let out = d.observe(&offline_with_member(), at(T0_SECS + 300));

    assert_eq!(titles(&out), ["No connection"]);
    assert_eq!(
        out[0].body,
        "Mesh Town has had no connection to other members for 5 minutes."
    );
    assert!(d
        .observe(&offline_with_member(), at(T0_SECS + 900))
        .is_empty());
}

#[test]
fn offline_short_silent() {
    let mut d = EventDetector::default();
    d.observe(&offline_with_member(), at(0));
    d.observe(&node("online"), at(200));
    assert!(
        d.observe(&offline_with_member(), at(400)).is_empty(),
        "the streak restarted"
    );
    assert!(d.observe(&offline_with_member(), at(600)).is_empty());
}

#[test]
fn offline_repeats_after_online() {
    let mut d = EventDetector::default();
    d.observe(&offline_with_member(), at(0));
    assert_eq!(d.observe(&offline_with_member(), at(300)).len(), 1);
    d.observe(&node("online"), at(310));
    d.observe(&offline_with_member(), at(320));

    assert_eq!(d.observe(&offline_with_member(), at(620)).len(), 1);
}

#[test]
fn offline_alone_silent() {
    let mut d = EventDetector::default();
    let alone = || offline_with_peers(json!([{"self": true}]));
    assert!(d.observe(&alone(), at(0)).is_empty());
    assert!(d.observe(&alone(), at(400)).is_empty());
    assert!(d.observe(&node("offline"), at(800)).is_empty());
}

#[test]
fn offline_notice_when_first_member_appears() {
    let mut d = EventDetector::default();
    d.observe(&offline_with_peers(json!([{"self": true}])), at(0));
    assert!(d
        .observe(&offline_with_peers(json!([{"self": true}])), at(400))
        .is_empty());

    let out = d.observe(&offline_with_member(), at(410));

    assert_eq!(titles(&out), ["No connection"]);
}

#[test]
fn release_newer_than_own_notifies_once() {
    let mut d = EventDetector::default();
    d.set_release(Some("v0.3.612".to_string()));
    let out = d.observe(&with_peer_version("0.3.611", "0.3.611"), at(0));

    assert_eq!(titles(&out), ["Update available"]);
    assert_eq!(out[0].body, "Mesh Town 0.3.612 is available.");
    assert!(d
        .observe(&with_peer_version("0.3.611", "0.3.611"), at(10))
        .is_empty());
}

#[test]
fn peer_version_newer_than_own_is_silent() {
    let mut d = EventDetector::default();
    assert!(d
        .observe(&with_peer_version("0.3.9", "0.3.99"), at(0))
        .is_empty());
}

#[test]
fn release_not_newer_or_not_a_version_is_silent() {
    let mut d = EventDetector::default();
    for release in [Some("v0.3.9"), Some("0.3.8"), Some("latest"), None] {
        d.set_release(release.map(str::to_string));
        let out = d.observe(&with_peer_version("0.3.9", "0.3.9"), at(0));
        assert!(out.is_empty(), "{release:?}");
    }
}

#[test]
fn release_ask_due_follows_the_table() {
    let now = at(100_000);
    let ago = |secs: u64| Some(now - Duration::from_secs(secs));
    assert!(release_ask_due(None, false, now));
    assert!(release_ask_due(None, true, now));
    assert!(!release_ask_due(ago(59), false, now));
    assert!(release_ask_due(ago(60), false, now));
    assert!(!release_ask_due(ago(86_399), true, now));
    assert!(release_ask_due(ago(86_400), true, now));
    assert!(!release_ask_due(ago(3_600), true, now));
}

#[test]
fn version_compare_cases() {
    assert_eq!(compare_versions("0.3.10", "0.3.9"), Some(1));
    assert_eq!(compare_versions("0.3.9", "0.3.10"), Some(-1));
    assert_eq!(compare_versions("v1.2", "1.2.0"), Some(0));
    assert_eq!(compare_versions("1.2.3-beta", "1.2.3"), None);
    assert_eq!(compare_versions("1.2.3", ""), None);
}

#[test]
fn reset_on_absent() {
    let mut d = EventDetector::default();
    d.observe(&exits(true), at(0));
    d.observe(&exits(false), at(10));
    d.reset();

    assert!(d.observe(&exits(false), at(20)).is_empty());
    assert!(
        d.observe(&exits(false), at(30)).is_empty(),
        "never online since the reset"
    );

    d.observe(&offline_with_member(), at(40));
    d.reset();
    assert!(
        d.observe(&offline_with_member(), at(400)).is_empty(),
        "the streak restarted"
    );
}

#[test]
fn exit_lost_with_strict_says_sites_do_not_open() {
    let mut d = EventDetector::default();
    let strict = |online: bool| {
        let mut s = exits(online);
        s.socks.strict = true;
        s
    };
    d.observe(&strict(true), at(0));
    d.observe(&strict(false), at(10));

    let out = d.observe(&strict(false), at(20));

    assert_eq!(out[0].body, "Berlin can't be reached. Sites don't open.");
}

fn two_exits(first: bool, second: bool) -> TraySnapshot {
    snap(json!({
        "node": {"status": "online", "version": "0.3.5"},
        "route": {"exits": [
            {"name": "Berlin", "online": first},
            {"name": "Oslo", "online": second},
        ]},
    }))
}

#[test]
fn exit_back_names_only_the_exits_that_are_online() {
    let mut d = EventDetector::default();
    d.observe(&two_exits(true, true), at(0));
    d.observe(&two_exits(false, false), at(10));
    let lost = d.observe(&two_exits(false, false), at(20));
    assert_eq!(
        lost[0].body,
        "Berlin, Oslo can't be reached. Sites open directly and see where you really are."
    );

    let out = d.observe(&two_exits(false, true), at(30));

    assert_eq!(titles(&out), ["Exit is back"]);
    assert_eq!(out[0].body, "Oslo can be reached again.");
}

fn town(slot: &str, label: Option<&str>) -> members::Town {
    members::Town {
        slot: Some(slot.to_string()),
        label: label.map(str::to_string),
    }
}

fn roster(ids: &[&str]) -> TraySnapshot {
    let mut peers = vec![json!({"self": true, "id_full": "me"})];
    peers.extend(
        ids.iter()
            .map(|i| json!({"id_full": i, "id": i, "name": format!("N-{i}")})),
    );
    snap(json!({"node": {"status": "online"}, "peers": peers}))
}

fn members_of(d: &mut EventDetector, ids: &[&str], t: &members::Town) -> Vec<Notice> {
    d.observe_members(&roster(ids), t).into_iter().collect()
}

#[test]
fn first_snapshot_does_not_announce_members() {
    let mut d = EventDetector::default();
    let t = town("a", Some("Home"));
    assert!(members_of(&mut d, &["x", "y"], &t).is_empty());
    d.reset();
    assert!(members_of(&mut d, &["x", "y", "z"], &t).is_empty());
    let none = snap(json!({"node": {"status": "online"}}));
    assert!(d.observe_members(&none, &t).is_none());
    assert!(members_of(&mut d, &["x", "y", "z", "w"], &t).is_empty());
}

#[test]
fn new_member_is_announced_once() {
    let mut d = EventDetector::default();
    let t = town("a", Some("Home"));
    assert!(members_of(&mut d, &["x"], &t).is_empty());

    let out = members_of(&mut d, &["x", "y"], &t);

    assert_eq!(titles(&out), ["Member joined"]);
    assert_eq!(out[0].body, "N-y joined \"Home\".");
    assert!(members_of(&mut d, &["x", "y"], &t).is_empty());
}

#[test]
fn many_new_members_at_once_are_not_announced() {
    let mut d = EventDetector::default();
    let t = town("a", None);
    members_of(&mut d, &["x"], &t);
    assert!(members_of(&mut d, &["x", "a", "b", "c", "d"], &t).is_empty());
    assert_eq!(
        members_of(&mut d, &["x", "a", "b", "c", "d", "e"], &t).len(),
        1
    );
}

#[test]
fn slot_change_does_not_announce() {
    let mut d = EventDetector::default();
    members_of(&mut d, &["x"], &town("a", Some("Home")));
    assert!(members_of(&mut d, &["x", "y"], &town("b", Some("Work"))).is_empty());
    let out = members_of(&mut d, &["x", "y", "z"], &town("b", Some("Work")));
    assert_eq!(out[0].body, "N-z joined \"Work\".");
}

#[test]
fn joined_body_names_town_and_member() {
    use crate::tray::app::tray_texts::member_joined_body;
    assert_eq!(
        member_joined_body("Ann", Some("Home"), false),
        "Ann joined \"Home\"."
    );
    assert_eq!(
        member_joined_body("Ann", None, false),
        "Ann joined your town."
    );
    let mut d = EventDetector::default();
    let t = town("a", None);
    members_of(&mut d, &["x"], &t);
    let nameless = snap(json!({"peers": [{"self": true, "id_full": "me"},
        {"id_full": "x"}, {"id_full": "q", "id": "q1"}]}));
    let out = d.observe_members(&nameless, &t).unwrap();
    assert_eq!(out.body, "q1 joined your town.");
}

#[test]
fn joined_body_after_own_invite_says_turn_off() {
    let t = town("a", Some("Home"));
    let mut d = EventDetector::default();
    members_of(&mut d, &["x"], &t);
    d.note_invite_copied();
    let out = members_of(&mut d, &["x", "y"], &t);
    assert_eq!(
        out[0].body,
        "N-y joined \"Home\". You can turn off this computer now."
    );
    let again = members_of(&mut d, &["x", "y", "z"], &t);
    assert_eq!(again[0].body, "N-z joined \"Home\".");
    let mut plain = EventDetector::default();
    members_of(&mut plain, &["x"], &t);
    assert_eq!(
        members_of(&mut plain, &["x", "y"], &t)[0].body,
        "N-y joined \"Home\"."
    );
}
