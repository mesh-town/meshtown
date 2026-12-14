use super::*;

#[test]
fn local_and_lan_sessions_pass() {
    assert!(refusal(Session::Local, |_| false).is_none());
    let lan = "192.168.1.9".parse().ok();
    assert!(refusal(Session::Ssh(lan), |_| true).is_none());
}

#[test]
fn far_client_names_the_address() {
    let far = "203.0.113.7".parse().ok();
    let text = refusal(Session::Ssh(far), |_| false).unwrap();
    assert!(text.contains("SSH session from 203.0.113.7"), "{text}");
    assert!(text.contains("connected through a network card"), "{text}");
}

#[test]
fn unknown_and_no_address_refuse() {
    assert!(refusal(Session::Ssh(None), |_| true).is_some());
    let text = refusal(Session::Unknown, |_| true).unwrap();
    assert!(
        text.contains("cannot tell") && text.contains("tmux"),
        "{text}"
    );
}
