//! The poller feeds good replies to the event detector: two polls with a lost exit give one notice.

use super::click_support::*;

use serde_json::{json, Value};

use crate::gui::tray::app::tray_texts::EXIT_LOST_TITLE;

fn state(exit_online: bool) -> Value {
    json!({
        "node": {"status": "online"},
        "route": {"state": "exit", "exits": [{"name": "Berlin", "online": exit_online}]},
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn lost_exit_notice_reaches_notify_fn_once() {
    let taps = Taps::default();
    let mut p = poller_on(1, &taps, Clipboard::Takes);

    p.watch_events(&state(true));
    p.watch_events(&state(false));
    p.watch_events(&state(false));
    p.watch_events(&state(false));

    let notices = taps.notices();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0].title, EXIT_LOST_TITLE);
    assert_eq!(
        notices[0].body,
        "Berlin can't be reached. Sites open directly and see where you really are."
    );
}
