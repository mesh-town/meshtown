use std::io::{Error, ErrorKind};

use std::net::IpAddr;

use super::*;

fn hold(apps: &[&str]) -> Hold {
    Hold {
        apps: apps.iter().map(ToString::to_string).collect(),
        paths: Vec::new(),
    }
}

fn reply(code: i32, stderr: &str) -> std::io::Result<Reply> {
    Ok(Reply {
        code: Some(code),
        stderr: stderr.to_string(),
    })
}

/// The lines of the chain, without the braces around it.
fn chain(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let start = lines
        .iter()
        .position(|l| l.starts_with("type filter"))
        .unwrap();
    lines[start + 1..lines.len() - 2].to_vec()
}

#[test]
fn all_apps_text_ends_with_drop() {
    let text = table_text(&hold(&[]), None);
    assert_eq!(chain(&text).last(), Some(&"drop"));
    assert!(!text.contains("skuid"));
    assert!(!text.contains(HOLD_TUN));
}

#[test]
fn selected_adds_hold_tun_and_root() {
    let text = table_text(&hold(&["curl"]), None);
    let rules = chain(&text);
    assert!(rules.contains(&"oifname \"mthold0\" accept"));
    assert!(rules.contains(&"meta skuid 0 accept"));
    assert_eq!(rules.last(), Some(&"drop"));
}

#[test]
fn lookup_to_the_tunnel_gateway_leaves_through_the_hold_device() {
    // given: the gateway of the tunnel is in no local network, so only the device rule lets its lookups out
    let text = table_text(&hold(&["curl"]), None);
    let v4 = text.lines().find(|l| l.contains("ip daddr")).unwrap();
    assert!(!v4.contains("192.0.2."));
    let rules = chain(&text);
    // when/then: that rule stands before the final drop
    let device = rules
        .iter()
        .position(|r| *r == "oifname \"mthold0\" accept");
    assert!(device.unwrap() < rules.len() - 1);
}

#[test]
fn text_passes_dns_dhcp_loopback_multicast() {
    let text = table_text(&hold(&[]), None);
    for rule in [
        "oifname \"lo\" accept",
        "tcp dport 53 accept",
        "udp dport 53 accept",
        "udp sport { 67, 68 } udp dport { 67, 68 } accept",
    ] {
        assert!(chain(&text).contains(&rule), "{rule}");
    }
    assert!(text.contains("224.0.0.0/4"));
    assert!(text.contains("ff00::/8"));
    assert!(text.contains("fe80::/10"));
}

#[test]
fn local_networks_listed_v4_and_v6() {
    let text = table_text(&hold(&[]), None);
    let v4 = text.lines().find(|l| l.contains("ip daddr")).unwrap();
    let v6 = text.lines().find(|l| l.contains("ip6 daddr")).unwrap();
    for net in [
        "127.0.0.0/8",
        "10.0.0.0/8",
        "172.16.0.0/12",
        "192.168.0.0/16",
    ] {
        assert!(v4.contains(net), "{net}");
        assert!(!v6.contains(net));
    }
    for net in ["::1/128", "fc00::/7"] {
        assert!(v6.contains(net), "{net}");
        assert!(!v4.contains(net));
    }
}

#[test]
fn replace_is_one_transaction() {
    let text = table_text(&hold(&[]), None);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "table inet meshtown");
    assert_eq!(lines[1], "delete table inet meshtown");
    assert!(lines[2].starts_with("table inet meshtown {"));
    assert!(text.contains("type filter hook output priority 0; policy accept;"));
}

#[test]
fn open_without_table_is_ok() {
    let gone = "Error: No such file or directory; did you mean table 'x' in family inet?";
    assert!(open_result(reply(1, gone)).is_ok());
    assert!(open_result(reply(0, "")).is_ok());
    assert!(open_result(reply(1, "Error: Operation not permitted")).is_err());
}

#[test]
fn nft_failure_is_error() {
    let err = close_result(reply(1, "Error: syntax error")).unwrap_err();
    assert!(err.to_string().contains("syntax error"));
    assert!(close_result(Ok(Reply {
        code: None,
        stderr: String::new()
    }))
    .is_err());
    assert!(close_result(reply(0, "")).is_ok());
}

#[test]
fn missing_nft_gives_install_hint() {
    let run = |_: &[&str], _: Option<&str>| Err(Error::from(ErrorKind::NotFound));
    let err = close_with(run, &hold(&[]), None).unwrap_err();
    assert!(err.to_string().starts_with("Install nftables"));
    assert!(open_with(run).is_ok());
}

#[test]
fn close_feeds_table_text_to_nft() {
    let mut seen = None;
    let run = |args: &[&str], input: Option<&str>| {
        seen = Some((args.join(" "), input.map(str::to_string)));
        reply(0, "")
    };
    close_with(run, &hold(&["curl"]), None).unwrap();
    let (args, input) = seen.unwrap();
    assert_eq!(args, "-f -");
    assert_eq!(input.unwrap(), table_text(&hold(&["curl"]), None));
}

#[test]
fn open_deletes_our_table() {
    let mut seen = None;
    let run = |args: &[&str], input: Option<&str>| {
        seen = Some((args.join(" "), input.map(str::to_string)));
        reply(0, "")
    };
    open_with(run).unwrap();
    assert_eq!(
        seen.unwrap(),
        ("delete table inet meshtown".to_string(), None)
    );
}

#[test]
fn launch_failure_other_than_missing_is_error() {
    let run = |_: &[&str], _: Option<&str>| Err(Error::from(ErrorKind::PermissionDenied));
    let err = close_with(run, &hold(&[]), None).unwrap_err();
    assert!(err.to_string().starts_with("cannot run nft"));
    assert!(open_with(run).is_err());
}

fn servers() -> Vec<IpAddr> {
    vec![
        "192.0.2.53".parse().unwrap(),
        "2001:db8::53".parse().unwrap(),
    ]
}

#[test]
fn dns_only_to_known_servers() {
    let text = table_text(&hold(&[]), Some(&servers()));
    let rules = chain(&text);
    for rule in [
        "ip daddr 192.0.2.53 tcp dport 53 accept",
        "ip daddr 192.0.2.53 udp dport 53 accept",
        "ip6 daddr 2001:db8::53 tcp dport 53 accept",
        "ip6 daddr 2001:db8::53 udp dport 53 accept",
    ] {
        assert!(rules.contains(&rule), "{rule}");
    }
    assert!(!rules.contains(&"tcp dport 53 accept"));
    assert!(!rules.contains(&"udp dport 53 accept"));
}

#[test]
fn dns_anywhere_when_servers_unknown() {
    let text = table_text(&hold(&[]), None);
    assert!(chain(&text).contains(&"tcp dport 53 accept"));
    assert!(chain(&text).contains(&"udp dport 53 accept"));
}

#[test]
fn empty_server_list_counts_as_unknown() {
    let text = table_text(&hold(&[]), Some(&[]));
    assert_eq!(text, table_text(&hold(&[]), None));
}

#[test]
fn dhcp_only_client_exchange() {
    let text = table_text(&hold(&[]), None);
    assert!(!text.contains("udp dport { 67, 68, 546, 547 }"));
    assert!(text.contains("udp sport { 67, 68 } udp dport { 67, 68 } accept"));
    assert!(text.contains("udp sport { 546, 547 } udp dport { 546, 547 } accept"));
}

const CGROUP_RULE: &str = "socket cgroupv2 level 2 \"system.slice/meshtown-tunnel.service\" accept";

fn chosen_with(rule: &str) -> Mutex<Option<String>> {
    Mutex::new(Some(rule.to_string()))
}

/// A runner that records the text of each call and answers with the next code of `codes`.
fn scripted<'a>(
    calls: &'a std::cell::RefCell<Vec<String>>,
    codes: &'a [i32],
) -> impl FnMut(&[&str], Option<&str>) -> std::io::Result<Reply> + 'a {
    move |_: &[&str], input: Option<&str>| {
        let mut log = calls.borrow_mut();
        log.push(input.unwrap_or_default().to_string());
        reply(codes[log.len() - 1], "Error: rejected")
    }
}

#[test]
fn selected_lets_out_service_cgroup() {
    let text = table_text_with(&hold(&["curl"]), None, CGROUP_RULE);
    let rules = chain(&text);
    let at = rules.iter().position(|r| *r == CGROUP_RULE).unwrap();
    assert_eq!(rules[at + 1], "drop");
    assert!(!text.contains("skuid"));
}

#[test]
fn all_apps_has_no_service_rule() {
    let text = table_text_with(&hold(&[]), None, CGROUP_RULE);
    assert!(!text.contains("cgroupv2"));
    assert!(!text.contains("skuid"));
}

#[test]
fn refused_cgroup_rule_falls_back_to_root() {
    let chosen = chosen_with(CGROUP_RULE);
    let calls = std::cell::RefCell::new(Vec::new());
    load_choosing(
        scripted(&calls, &[1, 0, 0]),
        &hold(&["curl"]),
        None,
        &chosen,
    )
    .unwrap();
    {
        let log = calls.borrow();
        assert_eq!(log.len(), 2);
        assert!(log[0].contains("cgroupv2") && !log[0].contains("skuid"));
        assert!(log[1].contains("meta skuid 0 accept") && !log[1].contains("cgroupv2"));
    }
    assert_eq!(chosen.lock().unwrap().as_deref(), Some(ROOT_RULE));
    load_choosing(
        scripted(&calls, &[1, 0, 0, 0]),
        &hold(&["curl"]),
        None,
        &chosen,
    )
    .unwrap();
    let log = calls.borrow();
    assert_eq!(log.len(), 3);
    assert!(log[2].contains("skuid"));
}

#[test]
fn second_load_answer_is_the_result() {
    let chosen = chosen_with(CGROUP_RULE);
    let calls = std::cell::RefCell::new(Vec::new());
    let err =
        load_choosing(scripted(&calls, &[1, 1]), &hold(&["curl"]), None, &chosen).unwrap_err();
    assert!(err.to_string().contains("rejected"));
    assert_eq!(calls.borrow().len(), 2);
    assert_eq!(chosen.lock().unwrap().as_deref(), Some(CGROUP_RULE));
}

#[test]
fn failed_second_load_keeps_cgroup_choice() {
    let chosen = chosen_with(CGROUP_RULE);
    let calls = std::cell::RefCell::new(Vec::new());
    let result = load_choosing(scripted(&calls, &[1, 1]), &hold(&["curl"]), None, &chosen);
    assert!(result.is_err());
    assert_eq!(calls.borrow().len(), 2);
    assert_eq!(chosen.lock().unwrap().as_deref(), Some(CGROUP_RULE));
}

#[test]
fn killed_nft_does_not_retry() {
    let chosen = chosen_with(CGROUP_RULE);
    let mut count = 0;
    let run = |_: &[&str], _: Option<&str>| {
        count += 1;
        Ok(Reply {
            code: None,
            stderr: String::new(),
        })
    };
    let result = load_choosing(run, &hold(&["curl"]), None, &chosen);
    assert!(result.is_err());
    assert_eq!(count, 1);
    assert_eq!(chosen.lock().unwrap().as_deref(), Some(CGROUP_RULE));
}

#[test]
fn root_rule_failure_does_not_retry() {
    let chosen = chosen_with(ROOT_RULE);
    let calls = std::cell::RefCell::new(Vec::new());
    let result = load_choosing(scripted(&calls, &[1, 0]), &hold(&["curl"]), None, &chosen);
    assert!(result.is_err());
    assert_eq!(calls.borrow().len(), 1);
}

#[test]
fn missing_nft_does_not_retry() {
    let chosen = chosen_with(CGROUP_RULE);
    let mut count = 0;
    let run = |_: &[&str], _: Option<&str>| {
        count += 1;
        Err(Error::from(ErrorKind::NotFound))
    };
    let err = load_choosing(run, &hold(&["curl"]), None, &chosen).unwrap_err();
    assert!(err.to_string().starts_with("Install nftables"));
    assert_eq!(count, 1);
}

#[test]
fn accepted_cgroup_rule_stays() {
    let chosen = chosen_with(CGROUP_RULE);
    let calls = std::cell::RefCell::new(Vec::new());
    load_choosing(scripted(&calls, &[0, 1]), &hold(&["curl"]), None, &chosen).unwrap();
    assert_eq!(calls.borrow().len(), 1);
    assert_eq!(chosen.lock().unwrap().as_deref(), Some(CGROUP_RULE));
}

#[test]
fn empty_list_failure_does_not_retry() {
    let chosen = chosen_with(CGROUP_RULE);
    let calls = std::cell::RefCell::new(Vec::new());
    let result = load_choosing(scripted(&calls, &[1, 0]), &hold(&[]), None, &chosen);
    assert!(result.is_err());
    assert_eq!(calls.borrow().len(), 1);
    assert_eq!(chosen.lock().unwrap().as_deref(), Some(CGROUP_RULE));
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_late_nft_is_an_error() {
    use std::time::Duration;

    use crate::tunnel::service::unix::timed::run_timed;

    let late = run_timed("/bin/sleep", &["5"], None, Duration::from_millis(200));
    let late = nft_reply(late).unwrap_err();
    assert_ne!(late.kind(), ErrorKind::NotFound);
    assert!(late.to_string().contains("did not answer"), "{late}");
    assert!(open_result(Err(late)).is_err());
    let absent = run_timed("/nonexistent/nft", &[], None, Duration::from_secs(1));
    assert_eq!(nft_reply(absent).unwrap_err().kind(), ErrorKind::NotFound);
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_refusal_of_nft_keeps_its_code_and_text() {
    use crate::tunnel::service::unix::timed::run_timed;

    let wait = std::time::Duration::from_secs(5);
    let refused = run_timed("/bin/sh", &["-c", "echo no >&2; exit 3"], None, wait);
    let reply = nft_reply(refused).unwrap();
    assert_eq!((reply.code, reply.stderr.as_str()), (Some(3), "no\n"));
    assert!(close_result(Ok(reply)).is_err());
}
