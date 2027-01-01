//! Tests of `service_sys`: whether the service manager knows a service by name.

use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::{installed_by_name, no_such_service, own_sid, present, user_of};

#[test]
fn user_of_asks_the_given_process() {
    assert!(user_of(std::ptr::null_mut()).is_err());
}

#[test]
fn user_of_this_process_is_own_sid() {
    // SAFETY: the pseudo handle of this process is always valid.
    let process = unsafe { GetCurrentProcess() };
    let sid = user_of(process).unwrap();
    assert!(sid.starts_with("S-1-"), "{sid}");
    assert_eq!(sid, own_sid().unwrap());
}

#[test]
fn installed_by_name_finds_a_service_every_windows_has() {
    assert!(installed_by_name("EventLog"));
}

#[test]
fn installed_by_name_is_false_for_an_unknown_name() {
    assert!(!installed_by_name("meshtown-no-such-service"));
}

#[test]
fn only_no_such_service_counts_as_absent() {
    let error = |code| windows_service::Error::Winapi(std::io::Error::from_raw_os_error(code));
    assert!(no_such_service(&error(1060)));
    // Code 5 is "access denied": the service can still be there.
    assert!(!no_such_service(&error(5)));
}

#[test]
fn only_no_such_service_makes_the_open_result_absent() {
    let error = |code| {
        Err::<(), _>(windows_service::Error::Winapi(
            std::io::Error::from_raw_os_error(code),
        ))
    };
    assert!(present(&Ok::<(), windows_service::Error>(())));
    assert!(present(&error(5)));
    assert!(!present(&error(1060)));
}
