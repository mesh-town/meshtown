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
        classify_with(Some("utun4"), Some("en0")),
        Ok("en0".to_string())
    );
}

#[test]
fn foreign_vpn_is_refused() {
    assert_eq!(
        classify_with(Some("utun4"), Some("utun7")),
        Err(GuardError::OtherTunnel("utun4".to_string()))
    );
}

#[test]
fn no_primary_is_refused() {
    assert_eq!(
        classify_with(Some("utun4"), None),
        Err(GuardError::OtherTunnel("utun4".to_string()))
    );
}

#[test]
fn physical_default_ignores_primary() {
    assert_eq!(
        classify_with(Some("en0"), Some("en1")),
        Ok("en0".to_string())
    );
    assert_eq!(classify_with(Some("en0"), None), Ok("en0".to_string()));
    assert_eq!(classify_with(None, Some("en0")), Err(GuardError::NoRoute));
}
