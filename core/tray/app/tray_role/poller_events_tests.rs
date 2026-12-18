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
    let now = at(10_000);
    let ago = |secs: u64| Some(now - Duration::from_secs(secs));
    assert!(release_ask_due(None, false, now));
    assert!(release_ask_due(None, true, now));
    assert!(!release_ask_due(ago(59), false, now));
    assert!(release_ask_due(ago(60), false, now));
    assert!(!release_ask_due(ago(3599), true, now));
    assert!(release_ask_due(ago(3600), true, now));
    assert!(!release_ask_due(ago(600), true, now));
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
