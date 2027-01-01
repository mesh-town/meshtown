//! A `TrayBackend` stub for tests: no event loop, no browser, no clipboard.

use std::time::Duration;

use super::backend::{PageError, TrayBackend};
use super::core::Core;
use crate::web_gui::probe::call_within;

/// The backend handed to `channel` in tests.
pub(crate) struct TestTray;

/// The shared test backend.
pub(crate) static TEST_TRAY: TestTray = TestTray;

impl TrayBackend for TestTray {
    fn run(&self, _core: Core) -> ! {
        unreachable!("tests never start the event loop")
    }

    fn wake(&self) {}

    fn open_url(&self, _url: &str) -> Result<(), String> {
        Ok(())
    }

    fn open_page(&self, url: &str) -> Result<(), PageError> {
        self.open_url(url).map_err(PageError::Browser)
    }

    fn close_window(&self) {}

    fn copy_to_clipboard(&self, _text: &str) -> Result<(), &'static str> {
        Ok(())
    }

    fn notify(&self, _title: &str, _body: &str) -> Result<(), &'static str> {
        Ok(())
    }
}

/// Signs in on the node at `port` with the token of `url` and returns the `via` of the session.
/// The call blocks: use it outside the async threads.
pub(crate) fn via_of(port: u16, url: &str) -> String {
    let (_, query) = url.split_once("?token=").expect("a token in the address");
    let token = query.split(['&', '#']).next().unwrap_or_default();
    let body = format!(r#"{{"token":"{token}"}}"#);
    let path = "/api/auth/token";
    let reply = call_within(Duration::from_secs(2), port, "", "POST", path, Some(&body));
    let Ok((200, answer)) = reply else {
        panic!("no sign-in: {reply:?}");
    };
    let json: serde_json::Value = serde_json::from_str(&answer).expect("a JSON answer");
    json["via"].as_str().expect("a via").to_string()
}
