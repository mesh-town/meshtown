//! Tests of the "Exit via…" rows by country.

use super::*;
use crate::tray::app::exit_menu::{exit_menu_from_snapshot, ExitMenu};
use crate::tray::app::local_api::stub_node::{overview_json, NetSpec};
use crate::tray::app::nets_menu::{groups_from_slots, nets_from_slots};
use crate::tray::app::nets_rows::exit_rows;
use crate::tray::app::overview::{parse_overview, visible_slots};
use crate::tray::app::snapshot::TraySnapshot;
use serde_json::{json, Value};

fn peer(name: &str, country: Option<&str>) -> Value {
    json!({"id": name, "id_full": name, "name": name, "country": country,
           "online": true, "exit": true})
}

fn menu(route: Value, peers: Vec<Value>) -> ExitMenu {
    let state = json!({"node": {"id": "me", "id_full": "me"}, "route": route, "peers": peers});
    exit_menu_from_snapshot(&TraySnapshot::from_value(&state))
}

fn direct(peers: Vec<Value>) -> ExitMenu {
    menu(json!({"state": "direct", "exits": []}), peers)
}

fn country(code: &str, peers: Vec<Value>) -> ExitMenu {
    menu(
        json!({"state": "direct", "exits": [], "country": code}),
        peers,
    )
}

fn chosen_member(name: &str, code: &str) -> Value {
    json!({"state": "exit", "exits": [
        {"id": name, "id_full": name, "name": name, "country": code, "online": true, "active": true}
    ]})
}

fn texts(rows: &[RowSpec]) -> Vec<&str> {
    rows.iter().map(|r| r.text.as_str()).collect()
}

#[test]
fn countries_go_by_code() {
    let menu = direct(vec![
        peer("alpha", Some("TH")),
        peer("beta", Some("CY")),
        peer("gamma", Some("RU")),
    ]);

    let rows = exit_rows(&menu);

    assert_eq!(texts(&rows), ["CY", "RU", "TH"]);
    assert!(rows.iter().all(|r| r.kind == RowKind::Submenu));
}

#[test]
fn any_is_first_and_then_the_members() {
    let menu = direct(vec![peer("beta", Some("RU")), peer("alpha", Some("RU"))]);

    let rows = exit_rows(&menu);

    let inside = &rows[0].children;
    assert_eq!(texts(inside), ["Any", "", "beta", "alpha"]);
    assert_eq!(inside[0].id, "country:RU");
    assert_eq!(inside[1].kind, RowKind::Separator);
    assert_eq!(inside[2].id, "exit:beta");
}

#[test]
fn a_member_without_a_country_stays_outside() {
    let menu = direct(vec![peer("alpha", None), peer("beta", Some("RU"))]);

    let rows = exit_rows(&menu);

    assert_eq!(texts(&rows), ["RU", "alpha"]);
    assert_eq!(rows[1].kind, RowKind::Check);
    assert_eq!(rows[1].id, "exit:alpha");
}

#[test]
fn a_member_label_has_no_country_tail() {
    let mut offline = peer("beta", Some("RU"));
    offline["online"] = json!(false);
    let menu = direct(vec![peer("alpha", Some("RU")), offline]);

    let rows = exit_rows(&menu);

    assert_eq!(
        texts(&rows[0].children),
        ["Any", "", "alpha", "beta (offline)"]
    );
}

#[test]
fn a_chosen_country_checks_any_and_marks_the_submenu() {
    let menu = country(
        "RU",
        vec![peer("alpha", Some("RU")), peer("beta", Some("TH"))],
    );

    let rows = exit_rows(&menu);

    assert_eq!(texts(&rows), ["✓ RU", "TH"]);
    assert!(rows[0].children[0].checked);
    assert!(!rows[0].children[2].checked);
    assert!(!rows[1].children[0].checked);
    assert!(!menu.nothing_chosen());
}

#[test]
fn a_chosen_member_marks_its_country_but_not_any() {
    let menu = menu(
        chosen_member("alpha", "RU"),
        vec![peer("alpha", Some("RU")), peer("beta", Some("TH"))],
    );

    let rows = exit_rows(&menu);

    assert_eq!(texts(&rows), ["✓ RU", "TH"]);
    assert!(!rows[0].children[0].checked);
    assert!(rows[0].children[2].checked);
}

#[test]
fn a_chosen_country_without_online_exits_stays_with_a_red_mark() {
    let mut offline = peer("alpha", Some("RU"));
    offline["online"] = json!(false);

    let with_offline = exit_rows(&country("RU", vec![offline]));
    let with_nobody = exit_rows(&country("RU", Vec::new()));

    assert_eq!(texts(&with_offline), ["🔴 RU"]);
    assert_eq!(texts(&with_nobody), ["🔴 RU"]);
    assert_eq!(texts(&with_nobody[0].children), ["Any"]);
    assert!(with_nobody[0].children[0].checked);
}

#[test]
fn two_towns_keep_their_headers() {
    let specs = [town("main", "friends"), town("ab12cd", "work")];
    let vis = visible_slots(parse_overview(&overview_json(&specs)).expect("a summary"));
    let mut menu = direct(Vec::new());
    menu.nets = nets_from_slots(&vis);
    menu.groups = groups_from_slots(&vis);
    menu.groups[0].items = direct(vec![peer("alpha", Some("RU"))]).items;
    menu.groups[1].country = Some("TH".to_string());

    let rows = exit_rows(&menu);

    assert_eq!(texts(&rows), ["friends", "RU", "", "work", "🔴 TH"]);
    assert_eq!(rows[0].kind, RowKind::Header);
    assert_eq!(rows[1].children[0].id, "country:main:RU");
    assert_eq!(rows[1].children[2].id, "exit:main:alpha");
    assert_eq!(rows[4].children[0].id, "country:ab12cd:TH");
}

fn town(slot: &'static str, label: &'static str) -> NetSpec<'static> {
    crate::tray::app::local_api::stub_node::empty_net(slot, label)
}
