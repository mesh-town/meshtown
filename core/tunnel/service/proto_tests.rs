use super::{parse, Request};
use crate::tunnel::apps::AppList;

#[test]
fn start_reads_port_and_apps() {
    let got = parse("start {\"socks\":1080,\"apps\":[\"chrome.exe\"]}\n").expect("a start");
    let apps = AppList::parse("chrome.exe");
    assert_eq!(
        got,
        Request::Start {
            socks: 1080,
            apps,
            hold: false
        }
    );
    assert_eq!(parse("status").unwrap(), Request::Status);
    assert_eq!(parse("stop\r\n"), Ok(Request::Stop));
}

#[test]
fn bad_requests_are_refused() {
    assert!(parse("start {\"socks\":0,\"apps\":[]}").is_err());
    assert!(parse("start {\"socks\":").is_err());
    assert!(parse("start").is_err());
    assert!(parse("stop now").is_err());
    assert!(parse("halt").is_err());
    assert!(parse(r#"start {"socks":1080,"apps":["a.exe\nb.exe"]}"#).is_err());
    assert!(parse(r#"start {"socks":1080,"x":1}"#).is_err());
}

#[test]
fn start_reads_hold() {
    let held = parse(r#"start {"socks":1080,"apps":[],"hold":true}"#).expect("a start");
    let Request::Start { hold, .. } = held else {
        panic!("not a start");
    };
    assert!(hold);
    let plain = parse(r#"start {"socks":1080,"apps":[]}"#).expect("a start");
    assert!(matches!(plain, Request::Start { hold: false, .. }));
    assert!(parse(r#"start {"socks":1080,"hold":true,"x":1}"#).is_err());
}

#[test]
fn reads_release() {
    assert_eq!(parse("release"), Ok(Request::Release));
    assert_eq!(parse("release\r\n"), Ok(Request::Release));
    assert_eq!(parse("release x"), Err("unknown command".to_string()));
}

#[test]
fn state_line_carries_proto() {
    let line = super::state_line("off", "", "");
    assert!(line.contains(r#""proto":4"#), "{line}");
}

#[test]
fn hold_request_parses() {
    let got = parse(r#"hold {"apps":["a.exe"],"hold":true}"#).expect("a hold");
    let apps = AppList::parse("a.exe");
    assert_eq!(got, Request::Hold { apps, hold: true });
    let plain = parse(r#"hold {"apps":[]}"#).expect("a hold");
    assert!(matches!(plain, Request::Hold { hold: false, .. }));
    assert!(parse("hold").is_err());
    assert!(parse(r#"hold {"apps":["a\nb"]}"#).is_err());
    assert!(parse(r#"hold {"apps":[],"x":1}"#).is_err());
}

#[test]
fn hold_word_round_trips() {
    let apps = vec!["a.exe".to_string(), "b c.exe".to_string()];
    let line = crate::tunnel::client::Cmd::hold(&apps, true).word();
    let got = parse(&line).expect("the word parses");
    assert_eq!(
        got,
        Request::Hold {
            apps: AppList::parse(&apps.join("\n")),
            hold: true
        }
    );
}

#[test]
fn status_carries_app_version() {
    let line = super::state_line("off", "", "");
    let json: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(json["version"], env!("CARGO_PKG_VERSION"), "{line}");
}
