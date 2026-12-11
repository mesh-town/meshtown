use super::*;

const PERM_URL: &str = "http://127.0.0.1:7070/?token=PERM#peers/x";

fn answer(urls: &str, password_set: bool) -> Option<(u16, String)> {
    let body = format!(r#"{{"urls":{urls},"expires_sec":600,"password_set":{password_set}}}"#);
    Some((200, body))
}

#[test]
fn swaps_the_permanent_token_for_the_one_time_token() {
    let got = rewrite(
        PERM_URL,
        answer(r#"["http://192.0.2.5:7070/?token=TEMP1"]"#, false),
    );
    assert_eq!(got, "http://127.0.0.1:7070/?token=TEMP1#peers/x");
    assert!(!got.contains("PERM") && !got.contains("192.0.2.5"), "{got}");
}

#[test]
fn keeps_other_query_parameters() {
    let got = rewrite(
        "http://127.0.0.1:7070/?net=a&token=PERM",
        answer(r#"["http://192.0.2.5:7070/?token=TEMP1"]"#, false),
    );
    assert_eq!(got, "http://127.0.0.1:7070/?net=a&token=TEMP1");
}

#[test]
fn password_set_gives_a_link_without_a_token() {
    let got = rewrite(PERM_URL, answer(r#"["http://192.0.2.5:7070/"]"#, true));
    assert_eq!(got, "http://127.0.0.1:7070/#peers/x");
}

#[test]
fn no_answer_gives_a_link_without_a_token() {
    let bad = [
        None,
        Some((403, "{}".to_string())),
        Some((200, "not json".to_string())),
        Some((200, r#"{"urls":[]}"#.to_string())),
    ];
    for case in bad {
        let got = rewrite(PERM_URL, case.clone());
        assert!(
            !got.contains("token=") && !got.contains("PERM"),
            "{case:?} {got}"
        );
        assert_eq!(got, "http://127.0.0.1:7070/#peers/x");
    }
}

#[test]
fn a_link_with_only_the_token_loses_the_query_mark() {
    assert_eq!(
        rewrite("http://127.0.0.1:7070/?token=PERM", None),
        "http://127.0.0.1:7070/"
    );
}

#[test]
fn url_without_a_token_is_not_sent_anywhere() {
    assert_eq!(for_browser("http://127.0.0.1:1/"), "http://127.0.0.1:1/");
}

#[test]
fn port_is_read_from_the_address() {
    assert_eq!(port_of("http://127.0.0.1:7070/?token=a"), Some(7070));
    assert_eq!(port_of("http://127.0.0.1/"), Some(80));
}

#[test]
fn non_200_answer_with_a_link_is_refused() {
    let body = r#"{"urls":["http://192.0.2.5:7070/?token=TEMP1"]}"#.to_string();
    let got = rewrite(PERM_URL, Some((500, body)));
    assert_eq!(got, "http://127.0.0.1:7070/#peers/x");
}

#[test]
fn unreadable_port_gives_no_port() {
    assert_eq!(port_of("http://127.0.0.1:x/?token=a"), None);
    assert_eq!(port_of("http://[::1]/?token=a"), None);
    assert_eq!(port_of("http://[::1]:7070/?token=a"), Some(7070));
    assert_eq!(
        for_browser("http://127.0.0.1:x/?token=PERM"),
        "http://127.0.0.1:x/"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn for_browser_asks_the_node_with_the_permanent_token() {
    use crate::gui::tray::app::local_api::tests::{start_fake, temp_dir, FAKE_TOKEN};
    let dir = temp_dir("browser-link");
    let (handle, _node) = start_fake(0, &dir).await;
    let port = handle.shared.port();
    let url = format!("http://127.0.0.1:{port}/?token={FAKE_TOKEN}#peers");
    let got = crate::node::output::spawn_blocking(move || for_browser(&url))
        .await
        .unwrap();
    let temp = param_of(&got, "token").expect("a one-time token");
    assert_ne!(temp, FAKE_TOKEN);
    assert!(!got.contains(FAKE_TOKEN), "{got}");
    assert!(
        got.starts_with(&format!("http://127.0.0.1:{port}/?token=")),
        "{got}"
    );
    let body = format!(r#"{{"token":"{temp}"}}"#);
    let reply = crate::node::output::spawn_blocking(move || {
        call_within(
            Duration::from_secs(2),
            port,
            "",
            "POST",
            "/api/auth/token",
            Some(&body),
        )
    })
    .await
    .unwrap();
    assert!(matches!(reply, Ok((200, _))), "{reply:?}");
}
