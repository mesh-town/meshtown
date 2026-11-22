use super::{parse, Request};
use crate::tunnel::apps::AppList;

#[test]
fn start_reads_port_and_apps() {
    let got = parse("start {\"socks\":1080,\"apps\":[\"chrome.exe\"]}\n").expect("a start");
    let apps = AppList::parse("chrome.exe");
    assert_eq!(got, Request::Start { socks: 1080, apps });
    assert_eq!(parse("status").unwrap(), Request::Status);
}

#[test]
fn bad_requests_are_refused() {
    assert!(parse("start {\"socks\":0,\"apps\":[]}").is_err());
    assert!(parse("start {\"socks\":").is_err());
    assert!(parse("start").is_err());
    assert!(parse("stop now").is_err());
    assert!(parse("halt").is_err());
}
