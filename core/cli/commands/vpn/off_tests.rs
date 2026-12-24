use super::*;

#[test]
fn no_service_asks_nothing() {
    let asked = release_after(false, || panic!("asked"));
    assert!(asked.is_ok());
}

#[test]
fn installed_service_is_asked() {
    let mut count = 0;
    release_after(true, || {
        count += 1;
        Release::Done
    })
    .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn lifted_protection_says_apps_go_online() {
    assert_eq!(
        said(Release::Done).unwrap(),
        "The VPN apps can go online again."
    );
}

#[test]
fn vpn_of_another_program_is_not_a_failure() {
    let line = release_after(true, || Release::Stranger);
    assert!(line.is_ok());
    assert!(said(Release::Stranger)
        .unwrap()
        .contains("Only that program can turn it off"));
}

#[test]
fn failure_tells_how_to_lift_the_protection() {
    let why = said(Release::Failed(anyhow::anyhow!(
        "the tunnel service is not reachable"
    )))
    .unwrap_err()
    .to_string();
    assert!(
        why.contains("did not let go of the network: the tunnel service is not reachable"),
        "{why}"
    );
    assert!(
        why.contains("Then run \"meshtown tunnel-service release\""),
        "{why}"
    );
}

#[cfg(all(feature = "tunnel", any(target_os = "macos", target_os = "linux")))]
#[test]
fn refusal_of_another_owner_is_stranger() {
    let answer = Err(anyhow::anyhow!(
        "the helper refused: \"the tunnel was started by another program\""
    ));
    assert!(matches!(release_of(answer), Release::Stranger));
}

#[cfg(all(feature = "tunnel", any(target_os = "macos", target_os = "linux")))]
#[test]
fn other_errors_stay_failures() {
    assert!(matches!(release_of(Ok(())), Release::Done));
    let answer = Err(anyhow::anyhow!("the tunnel service is not reachable"));
    assert!(matches!(release_of(answer), Release::Failed(_)));
}
