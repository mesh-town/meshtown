//! Tests of `service_sys`: whether the service manager knows a service by name.

use super::installed_by_name;

#[test]
fn installed_by_name_finds_a_service_every_windows_has() {
    assert!(installed_by_name("EventLog"));
}

#[test]
fn installed_by_name_is_false_for_an_unknown_name() {
    assert!(!installed_by_name("meshtown-no-such-service"));
}
