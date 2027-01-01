use serde_json::{json, Value};

use super::*;
use crate::cli::commands::client::Target;
use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};

fn two_nets() -> Vec<Value> {
    vec![
        json!({"id": "main", "label": "home", "id_hex": "aa", "status": "online",
               "peers_online": 2, "peers_total": 3, "exit_enabled": true, "proxy": true}),
        json!({"id": "k3j2h4", "label": "work", "id_hex": "bb", "status": "connecting",
               "peers_online": 0, "peers_total": 1, "exit_enabled": false, "proxy": false}),
    ]
}

#[test]
fn lines_for_two_nets_with_exit_and_proxy() {
    let lines = status_lines(&two_nets());
    assert_eq!(lines[0], "home\tonline\t2/3 others online\texit\tproxy");
    assert_eq!(lines[1], "work\tconnecting\t0/1 others online");
}

#[test]
fn line_for_node_without_network() {
    let net = json!({"id": "main", "label": null, "id_hex": null, "status": "no_key",
                     "peers_online": 0, "peers_total": 0});
    assert_eq!(
        status_lines(&[net]),
        ["(no town)\tno_key\t0/0 others online"]
    );
}

fn nets_reply(status: &str, id_hex: Value) -> Value {
    json!({"nets": [{"id": "main", "label": "home", "id_hex": id_hex, "status": status}]})
}

#[test]
fn wait_step_online_is_done() {
    let nets = nets_reply("online", json!("aa"));
    assert_eq!(wait_step(Ok(&nets), None), WaitStep::Done);
}

#[test]
fn wait_step_offline_waits() {
    let nets = nets_reply("connecting", json!("aa"));
    assert_eq!(wait_step(Ok(&nets), None), WaitStep::Wait);
}

#[test]
fn wait_step_without_network_fails() {
    let nets = nets_reply("no_key", Value::Null);
    assert_eq!(
        wait_step(Ok(&nets), None),
        WaitStep::Fail("no town to wait for".into())
    );
}

#[test]
fn wait_step_not_running_waits() {
    let err = anyhow::Error::new(NotRunning { port: 7777 }).context("looking");
    assert_eq!(wait_step(Err(&err), None), WaitStep::Wait);
}

#[test]
fn wait_step_other_error_fails() {
    let err = anyhow::anyhow!("boom");
    assert_eq!(wait_step(Err(&err), None), WaitStep::Fail("boom".into()));
}

#[test]
fn wait_step_follows_the_chosen_slot() {
    let nets = json!({"nets": two_nets()});
    assert_eq!(wait_step(Ok(&nets), Some("k3j2h4")), WaitStep::Wait);
    assert_eq!(wait_step(Ok(&nets), Some("main")), WaitStep::Done);
}

#[test]
fn shown_nets_keeps_only_the_chosen_slot() {
    let overview = json!({"nets": two_nets()});
    assert_eq!(shown_nets(&overview, Some("k3j2h4")).len(), 1);
    assert_eq!(shown_nets(&overview, None).len(), 2);
}

fn excluded_net(extra: Value) -> Value {
    let mut net = json!({"id": "main", "label": "home", "id_hex": "aa", "status": "excluded",
                         "peers_online": 0, "peers_total": 2, "me_excluded": true});
    for (k, v) in extra.as_object().unwrap() {
        net[k] = v.clone();
    }
    net
}

fn excluded_lines(net: Value) -> Vec<String> {
    let nets = [net, two_nets().remove(1)];
    status_lines(&nets)
}

#[test]
fn excluded_net_prints_reason_line() {
    let lines = excluded_lines(excluded_net(
        json!({"excluded_by": "anna", "excluded_reason": "spam"}),
    ));
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[1], "Removed by an admin: spam");
    assert!(lines[2].starts_with("work\t"), "{lines:?}");
}

#[test]
fn excluded_net_without_reason_says_not_given() {
    let lines = excluded_lines(excluded_net(
        json!({"excluded_by": "anna", "excluded_reason": null}),
    ));
    assert_eq!(lines[1], "Removed by an admin: no reason given");
}

#[test]
fn old_node_without_the_key_prints_nothing_extra() {
    let lines = excluded_lines(excluded_net(json!({})));
    assert_eq!(lines.len(), 2, "{lines:?}");
}

#[test]
fn esc_in_reason_does_not_reach_the_terminal() {
    let lines = excluded_lines(excluded_net(
        json!({"excluded_by": "anna", "excluded_reason": "\u{1b}]0;x\u{7}"}),
    ));
    let all = lines.join("\n");
    assert!(!all.contains('\u{1b}') && !all.contains('\u{7}'), "{all:?}");
    assert!(lines[1].starts_with("Removed by an admin: "), "{lines:?}");
}

#[test]
fn left_node_prints_no_excluded_line() {
    let lines = excluded_lines(excluded_net(
        json!({"excluded_by": null, "excluded_reason": null}),
    ));
    assert_eq!(lines.len(), 2, "{lines:?}");
}

#[test]
fn vpn_line_follows_the_nets_when_on() {
    let overview = json!({"tunnel": {"enabled": true, "status": "on"}});
    let lines = all_lines(&overview, &two_nets());
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[2], "VPN\ton");
}

#[test]
fn no_vpn_line_without_block_or_when_off() {
    assert_eq!(all_lines(&json!({}), &two_nets()).len(), 2);
    let off = json!({"tunnel": {"enabled": false, "status": "off"}});
    assert_eq!(all_lines(&off, &two_nets()).len(), 2);
}

#[test]
fn vpn_line_shows_the_error() {
    let bad = json!({"tunnel": {"enabled": true, "status": "error", "error": "no tun"}});
    let lines = all_lines(&bad, &[]);
    assert_eq!(lines, ["VPN\terror\tno tun"]);
}

fn town(status: &str, total: u64) -> Value {
    json!({"id": "main", "label": "home", "id_hex": "aa", "status": status,
           "peers_online": 0, "peers_total": total})
}

#[test]
fn lonely_town_says_only_you() {
    let lonely = status_lines(&[town("offline", 0)]);
    assert_eq!(lonely[0], "home\tonly you\t0/0 others online");
    let crowded = status_lines(&[town("offline", 2)]);
    assert_eq!(crowded[0], "home\toffline\t0/2 others online");
}

#[test]
fn lonely_hint_only_for_lonely_town() {
    let lonely = hint_lines(&[town("offline", 0)]);
    assert_eq!(lonely.len(), 1, "{lonely:?}");
    assert!(
        lonely[0].starts_with("Nobody else is in the town yet."),
        "{lonely:?}"
    );
    assert!(lonely[0].ends_with(" invite"), "{lonely:?}");
    assert!(hint_lines(&[town("offline", 2)]).is_empty());
    assert!(hint_lines(&[town("online", 0)]).is_empty());
}

#[test]
fn no_town_hint_names_join_and_create() {
    let net = json!({"id": "main", "label": null, "id_hex": null, "status": "no_key",
                     "peers_online": 0, "peers_total": 0});
    let lines = hint_lines(&[net]);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].contains(" join "), "{lines:?}");
    assert!(lines[1].contains(" town create <name>"), "{lines:?}");
}

#[test]
fn timeout_of_lonely_town_has_the_invite_hint() {
    let lonely = Seen {
        status: Some("offline".into()),
        lonely: true,
        refused: None,
    };
    let text = lonely.timed_out(5).to_string();
    assert!(
        text.starts_with("The town is not online after 5 seconds."),
        "{text}"
    );
    assert!(text.contains("Nobody else is in the town yet."), "{text}");
    let crowded = Seen {
        status: Some("offline".into()),
        lonely: false,
        refused: None,
    };
    let text = crowded.timed_out(5).to_string();
    assert!(!text.contains("Nobody else"), "{text}");
}

#[test]
fn status_names_the_unproven_page() {
    let stranger = Stranger::start(STRANGER_ANSWERS[1]);
    let dir = std::env::temp_dir().join(format!("status_proof-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("web-token"), "PERM").unwrap();
    let g = Globals {
        config: Some(dir.join("config.json")),
        web_port: Some(stranger.port),
        ..Default::default()
    };
    let head = format!(
        "The program on port {} did not prove that it is the Mesh Town node with these settings. No token was sent.",
        stranger.port
    );
    let with_config = Node::connect(&g).err().expect("a stranger").to_string();
    assert_eq!(
        with_config,
        format!("{head} Check that --config points at the settings of the running Mesh Town. If you updated Mesh Town, restart it.")
    );
    let mut target = Target::resolve(g.config.clone(), g.web_port).unwrap();
    target.config_given = false;
    let error = target
        .call("GET", "/api/nets", None)
        .expect_err("a stranger");
    assert_eq!(
        target.link_error(error).to_string(),
        format!("{head} Run the command as the user that runs Mesh Town, or use --config. If you updated Mesh Town, restart it.")
    );
    assert!(!stranger.saw("PERM"));
    let _ = std::fs::remove_dir_all(&dir);
}
