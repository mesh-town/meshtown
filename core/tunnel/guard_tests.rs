use super::guard::{classify, GuardError};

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
