use super::*;
use crate::tray::test_tray::via_of;
use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};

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
    let stranger = Stranger::start(STRANGER_ANSWERS[0]);
    let url = format!("http://127.0.0.1:{}/", stranger.port);
    assert_eq!(for_browser(&url), None);
    assert_eq!(for_window(&url), None);
    assert!(!is_own_node(&url));
    assert_eq!(stranger.connections(), 0);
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
    assert_eq!(for_browser("http://127.0.0.1:x/?token=PERM"), None);
    assert!(!is_own_node("http://127.0.0.1:x/?token=PERM"));
}

#[tokio::test(flavor = "multi_thread")]
async fn for_browser_asks_the_node_with_the_permanent_token() {
    use crate::tray::app::local_api::tests::{start_fake, temp_dir, FAKE_TOKEN};
    let dir = temp_dir("browser-link");
    let (handle, _node) = start_fake(0, &dir).await;
    let port = handle.shared.port();
    let url = format!("http://127.0.0.1:{port}/?token={FAKE_TOKEN}#peers");
    let got = crate::node::output::spawn_blocking(move || for_browser(&url))
        .await
        .unwrap()
        .expect("an address");
    let temp = param_of(&got, "token").expect("a one-time token");
    assert_ne!(temp, FAKE_TOKEN);
    assert!(!got.contains(FAKE_TOKEN), "{got}");
    assert!(
        got.starts_with(&format!("http://127.0.0.1:{port}/?token=")),
        "{got}"
    );
    let via = crate::node::output::spawn_blocking(move || via_of(port, &got))
        .await
        .unwrap();
    assert_eq!(via, "temp", "a browser link must not skip the password");
}

#[tokio::test(flavor = "multi_thread")]
async fn window_link_has_no_permanent_token() {
    use crate::tray::app::local_api::tests::{start_fake, temp_dir, FAKE_TOKEN};
    let dir = temp_dir("window-link");
    let (handle, _node) = start_fake(0, &dir).await;
    let port = handle.shared.port();
    let url = format!("http://127.0.0.1:{port}/?token={FAKE_TOKEN}#peers");
    let got = crate::node::output::spawn_blocking(move || for_window(&url))
        .await
        .unwrap()
        .expect("an address");
    assert!(
        !got.contains(FAKE_TOKEN),
        "the window got the permanent token"
    );
    assert!(param_of(&got, "token").is_some(), "no one-time token");
    assert!(
        got.starts_with(&format!("http://127.0.0.1:{port}/?token=")) && got.ends_with("#peers"),
        "the address or the section changed"
    );
    let via = crate::node::output::spawn_blocking(move || via_of(port, &got))
        .await
        .unwrap();
    assert_eq!(via, "token", "not a sign-in with the token");
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_stranger_gives_no_address() {
    for (answer, link) in [
        (
            STRANGER_ANSWERS[0],
            for_window as fn(&str) -> Option<String>,
        ),
        (STRANGER_ANSWERS[1], for_browser),
    ] {
        let stranger = Stranger::start(answer);
        let url = format!("http://127.0.0.1:{}/?token=PERM#peers", stranger.port);
        assert_eq!(link(&url), None);
        assert!(!is_own_node(&url));
        assert!(stranger.connections() > 0);
        assert!(!stranger.saw("PERM"));
    }
}

#[test]
fn malformed_token_is_not_a_proof() {
    // Without a well-formed token `call_within` asks for no proof and takes any answer.
    let stranger = Stranger::start(STRANGER_ANSWERS[0]);
    for token in ["", "a-b", "a%20b"] {
        let url = format!("http://127.0.0.1:{}/?token={token}", stranger.port);
        assert!(!is_own_node(&url), "{token:?}");
        assert_eq!(for_window(&url), None, "{token:?}");
        assert_eq!(for_browser(&url), None, "{token:?}");
    }
    assert_eq!(stranger.connections(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn own_node_is_proven() {
    use crate::tray::app::local_api::tests::{start_fake, temp_dir, FAKE_TOKEN};
    let dir = temp_dir("own-node");
    let (handle, _node) = start_fake(0, &dir).await;
    let port = handle.shared.port();
    crate::node::output::spawn_blocking(move || {
        let address = |t: &str| format!("http://127.0.0.1:{port}/?token={t}");
        assert!(is_own_node(&address(FAKE_TOKEN)));
        assert!(!is_own_node(&address("OTHER")), "another token");
    })
    .await
    .unwrap();
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proven_node_without_a_link_gives_the_plain_address() {
    use crate::tray::app::local_api::tests::{start_fake, temp_dir, FAKE_TOKEN};
    let dir = temp_dir("no-link");
    let (handle, _node) = start_fake(0, &dir).await;
    let port = handle.shared.port();
    let url = format!("http://127.0.0.1:{port}/?token={FAKE_TOKEN}#peers");
    // With a password, a proven node gives a link without a token.
    let got = crate::node::output::spawn_blocking(move || {
        let body = Some(r#"{"password":"long enough password"}"#);
        let path = "/api/auth/password";
        let set = call_within(BROWSER_TIMEOUT, port, FAKE_TOKEN, "PUT", path, body);
        assert!(matches!(set, Ok((200, _))), "{set:?}");
        for_browser(&url)
    })
    .await
    .unwrap();
    assert_eq!(got, Some(format!("http://127.0.0.1:{port}/#peers")));
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(&dir);
}
