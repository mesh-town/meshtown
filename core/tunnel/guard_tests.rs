use super::guard::{classify, classify_with, GuardError};

#[test]
fn utun_default_is_conflict() {
    for name in ["utun3", "wg0", "tun0", "tap1"] {
        assert_eq!(
            classify(Some(name)),
            Err(GuardError::OtherTunnel(name.to_string()))
        );
    }
}

#[test]
fn en0_default_is_ok() {
    assert_eq!(classify(Some("en0")), Ok("en0".to_string()));
    assert_eq!(classify(Some("eth0")), Ok("eth0".to_string()));
}

#[test]
fn no_default_route_is_refused() {
    assert_eq!(classify(None), Err(GuardError::NoRoute));
}

#[test]
fn own_tunnel_route_takes_primary() {
    assert_eq!(
        classify_with(Some("utun10"), Some("en0"), Some("utun10")),
        Ok("en0".to_string())
    );
}

#[test]
fn foreign_utun_with_physical_primary_is_refused() {
    assert_eq!(
        classify_with(Some("utun4"), Some("en0"), Some("utun10")),
        Err(GuardError::OtherTunnel("utun4".to_string()))
    );
}

#[test]
fn no_hold_mark_is_refused() {
    assert_eq!(
        classify_with(Some("utun4"), Some("en0"), None),
        Err(GuardError::OtherTunnel("utun4".to_string()))
    );
}

#[test]
fn foreign_vpn_is_refused() {
    assert_eq!(
        classify_with(Some("utun10"), Some("utun7"), Some("utun10")),
        Err(GuardError::OtherTunnel("utun10".to_string()))
    );
}

#[test]
fn no_primary_is_refused() {
    assert_eq!(
        classify_with(Some("utun10"), None, Some("utun10")),
        Err(GuardError::OtherTunnel("utun10".to_string()))
    );
}

#[test]
fn physical_default_ignores_primary() {
    assert_eq!(
        classify_with(Some("en0"), Some("en1"), None),
        Ok("en0".to_string())
    );
    assert_eq!(
        classify_with(Some("en0"), None, None),
        Ok("en0".to_string())
    );
    assert_eq!(
        classify_with(None, Some("en0"), None),
        Err(GuardError::NoRoute)
    );
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn tunnel_route_asks_primary_only_then() {
    use super::guard::classify_route;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let got = classify_route(Some("utun10".into()), || {
        (Some("en0".into()), Some("utun10".into()))
    })
    .await;
    assert_eq!(got, Ok("en0".to_string()));

    let asked = Arc::new(AtomicBool::new(false));
    let flag = asked.clone();
    let got = classify_route(Some("en0".into()), move || {
        flag.store(true, Ordering::SeqCst);
        (Some("en1".into()), Some("utun10".into()))
    })
    .await;
    assert_eq!(got, Ok("en0".to_string()));
    assert!(!asked.load(Ordering::SeqCst));
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn classify_route_refuses_a_tunnel_that_is_not_the_hold_one() {
    use super::guard::classify_route;

    let other = Err(GuardError::OtherTunnel("utun4".to_string()));
    let got = classify_route(Some("utun4".into()), || {
        (Some("en0".into()), Some("utun10".into()))
    })
    .await;
    assert_eq!(got, other);
    let got = classify_route(Some("utun4".into()), || (Some("en0".into()), None)).await;
    assert_eq!(got, other);
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn refreshed_route_under_own_tunnel_takes_primary() {
    use super::guard::refreshed_route;

    let got = refreshed_route(Some("utun5".into()), || (Some("en1".into()), None)).await;
    assert_eq!(got, Ok("en1".to_string()));
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn refreshed_route_with_tunnel_primary_is_refused() {
    use super::guard::refreshed_route;

    let got = refreshed_route(Some("utun5".into()), || (Some("utun7".into()), None)).await;
    assert_eq!(got, Err(GuardError::OtherTunnel("utun5".to_string())));
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn refreshed_route_without_primary_is_refused() {
    use super::guard::refreshed_route;

    let got = refreshed_route(Some("utun5".into()), || (None, None)).await;
    assert_eq!(got, Err(GuardError::OtherTunnel("utun5".to_string())));
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn refreshed_route_on_physical_default_does_not_read() {
    use super::guard::refreshed_route;

    let got = refreshed_route(
        Some("en0".into()),
        || -> (Option<String>, Option<String>) { panic!("must not read") },
    )
    .await;
    assert_eq!(got, Ok("en0".to_string()));
    let got = refreshed_route(None, || -> (Option<String>, Option<String>) {
        panic!("must not read")
    })
    .await;
    assert_eq!(got, Err(GuardError::NoRoute));
}

#[cfg(target_os = "macos")]
#[test]
fn hold_mark_is_read_from_the_service_folder() {
    use super::guard::reads;
    use super::service::proto::HOLD_TUN_FILE;

    let dir = std::env::temp_dir().join(format!("mt-guard-mark-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let own = |dir: &std::path::Path| reads(dir.to_path_buf())().1;
    assert_eq!(own(&dir), None);
    std::fs::write(dir.join(HOLD_TUN_FILE), "").unwrap();
    assert_eq!(own(&dir), None);
    std::fs::write(dir.join(HOLD_TUN_FILE), "utun10\n").unwrap();
    assert_eq!(own(&dir), Some("utun10".to_string()));
    let _ = std::fs::remove_dir_all(&dir);
}
