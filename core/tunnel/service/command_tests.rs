#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
#[tokio::test]
async fn off_windows_macos_and_linux_the_service_commands_fail() {
    use super::super::args::ServiceCommand;
    let sid = "S-1-5-21-1-2-3-1001".to_string();
    for command in [ServiceCommand::Run, ServiceCommand::Install { user: sid }] {
        let err = super::run_command(command).await.unwrap_err();
        assert!(err.to_string().contains("only on Windows, macOS and Linux"));
    }
}

#[test]
fn release_text_by_answer() {
    use crate::tunnel::client::parse_reply;
    let ok = parse_reply(r#"{"state":"idle"}"#);
    assert_eq!(
        super::release_outcome(ok).unwrap(),
        "The VPN apps can go online again."
    );
    let refused = parse_reply(r#"{"error":"no hold"}"#);
    let why = super::release_outcome(refused).unwrap_err().to_string();
    assert!(
        why.starts_with("the VPN service refused to lift the protection: "),
        "{why}"
    );
    assert!(why.contains("no hold"), "{why}");
    let none = super::release_outcome(Err(anyhow::anyhow!("the tunnel service is not reachable")));
    assert!(none.unwrap_err().to_string().contains("not reachable"));
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
#[tokio::test]
async fn release_off_windows_macos_and_linux() {
    use super::super::args::ServiceCommand;
    let err = super::run_command(ServiceCommand::Release)
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), super::NOT_HERE);
    assert!(err.to_string().contains("only on Windows, macOS and Linux"));
}

#[test]
fn release_succeeds_only_on_a_state_line_for_the_release_word() {
    use crate::tunnel::client::{parse_reply, Cmd};
    assert_eq!(Cmd::Release.word(), "release");
    for junk in [
        "",
        "\n",
        "garbage",
        "{}",
        r#"{"state":5}"#,
        r#"{"iface":"en0"}"#,
    ] {
        let why = super::release_outcome(parse_reply(junk))
            .unwrap_err()
            .to_string();
        assert!(
            why.starts_with("cannot reach the VPN service: "),
            "{junk:?} -> {why}"
        );
    }
}

#[test]
fn release_outcome_tells_refused_from_unreachable() {
    use crate::tunnel::client::parse_reply;
    let refused = super::release_outcome(parse_reply(r#"{"error":"not yours"}"#));
    let why = refused.unwrap_err().to_string();
    assert!(!why.contains("cannot reach"), "{why}");
    assert!(why.contains("refused to lift the protection"), "{why}");
    assert!(why.contains("not yours"), "{why}");
    let gone = super::release_outcome(Err(anyhow::anyhow!("the pipe is missing")));
    assert_eq!(
        gone.unwrap_err().to_string(),
        "cannot reach the VPN service: the pipe is missing"
    );
}
