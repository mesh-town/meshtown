use super::super::strict_with;
use super::TunnelStatus;

#[test]
fn closes_apps_only_starting_or_on() {
    assert!(TunnelStatus::Starting.closes_apps());
    assert!(TunnelStatus::On {
        iface: "en0".into()
    }
    .closes_apps());
    assert!(!TunnelStatus::Off.closes_apps());
    assert!(!TunnelStatus::Error("x".into()).closes_apps());
    assert!(!TunnelStatus::NeedsRepair.closes_apps());
}

#[test]
fn strict_with_cases() {
    let on = TunnelStatus::On {
        iface: "en0".into(),
    };
    assert!(!strict_with(false, None));
    assert!(strict_with(true, None));
    assert!(strict_with(false, Some(&on)));
    assert!(!strict_with(false, Some(&TunnelStatus::Off)));
}
