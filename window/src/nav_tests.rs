use super::*;

fn origin() -> Origin {
    Origin::parse("http://127.0.0.1:7777/?token=t").unwrap()
}

#[test]
fn same_origin_is_allowed() {
    let o = origin();
    assert!(o.allows("http://127.0.0.1:7777/"));
    assert!(o.allows("http://127.0.0.1:7777"));
    assert!(o.allows("http://127.0.0.1:7777/page?x=1#top"));
    assert!(o.allows("http://127.0.0.1:7777?x=1"));
}

#[test]
fn other_port_goes_out() {
    let o = origin();
    assert!(!o.allows("http://127.0.0.1:7778/"));
    assert!(!o.allows("http://127.0.0.1/"));
    assert!(!o.allows("http://127.0.0.1:07777/"));
    assert!(!o.allows("http://127.0.0.1:77770/"));
}

#[test]
fn localhost_name_goes_out() {
    let o = origin();
    assert!(!o.allows("http://localhost:7777/"));
    assert!(!o.allows("http://127.0.0.2:7777/"));
    assert!(!o.allows("http://[::1]:7777/"));
}

#[test]
fn https_goes_out() {
    let o = origin();
    assert!(!o.allows("https://127.0.0.1:7777/"));
    assert!(!o.allows("file:///etc/passwd"));
    assert!(!o.allows("javascript:alert(1)"));
    assert!(is_web_link("https://example.org/"));
    assert!(is_web_link("http://example.org/a?b=c"));
    assert!(!is_web_link("file:///etc/passwd"));
    assert!(!is_web_link("javascript:alert(1)"));
    assert!(!is_web_link("https://example.org/ --flag"));
}

#[test]
fn userinfo_trick_goes_out() {
    let o = origin();
    assert!(!o.allows("http://127.0.0.1:7777@evil.example/"));
    assert!(!o.allows("http://127.0.0.1:7777\\@evil.example/"));
    assert!(!o.allows("http://user@127.0.0.1:7777/"));
}

#[test]
fn first_line_must_be_open() {
    assert_eq!(Origin::from_first_command(&Command::Show), None);
    let open = Command::Open("http://127.0.0.1:7777/?token=t".to_string());
    assert_eq!(Origin::from_first_command(&open), Some(origin()));
    let outside = Command::Open("https://example.org/".to_string());
    assert_eq!(Origin::from_first_command(&outside), None);
}

#[test]
fn port_zero_is_not_an_origin() {
    assert_eq!(Origin::parse("http://127.0.0.1:0/"), None);
}

#[test]
fn control_and_backslash_go_out() {
    assert_eq!(Origin::parse("http://127.0.0.1:7777/a\\b"), None);
    assert_eq!(Origin::parse("http://127.0.0.1:7777/a b"), None);
    assert_eq!(Origin::parse("http://127.0.0.1:7777/?token=t\nshow"), None);
}

#[test]
fn route_keeps_own_origin_and_sends_rest_out() {
    let o = origin();
    let mut sent: Vec<String> = Vec::new();
    assert!(route(o, "http://127.0.0.1:7777/x", |u| sent.push(u.to_string())));
    assert!(sent.is_empty());
    assert!(!route(o, "https://example.org/", |u| sent.push(u.to_string())));
    assert_eq!(sent, vec!["https://example.org/".to_string()]);
    assert!(!route(o, "http://127.0.0.1:7777@evil.example/", |_| {}));
}
