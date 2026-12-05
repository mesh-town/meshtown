use super::*;

#[test]
fn title_then_body_after_app_name() {
    let args = args("The title", "The body");

    assert_eq!(
        args,
        ["--app-name", APP_NAME, "--", "The title", "The body"]
    );
}

#[test]
fn sandbox_uses_portal() {
    assert_eq!(route(true), Route::Portal);
}

#[test]
fn host_uses_notify_send() {
    assert_eq!(route(false), Route::NotifySend);
}
