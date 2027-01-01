use super::*;
use crate::tray::core::Core;
use crate::tray::test_tray::TEST_TRAY;
use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};

#[test]
fn the_window_of_a_stranger_gets_no_token() {
    let stranger = Stranger::start(STRANGER_ANSWERS[1]);
    let url = format!("http://127.0.0.1:{}/?token=PERM", stranger.port);
    let mut seen = String::new();
    let got = open_page_in(&TEST_TRAY, &url, |address| {
        seen = address.to_string();
        true
    });
    assert_eq!(got, Ok(()));
    assert_eq!(seen, format!("http://127.0.0.1:{}/", stranger.port));
}

/// Keeps the addresses that go to the browser.
#[derive(Default)]
struct Browser(std::sync::Mutex<Vec<String>>);

impl TrayBackend for Browser {
    fn run(&self, _core: Core) -> ! {
        unreachable!("tests never start the event loop")
    }

    fn wake(&self) {}

    fn open_url(&self, url: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(url.to_string());
        Ok(())
    }

    fn copy_to_clipboard(&self, _text: &str) -> Result<(), &'static str> {
        Ok(())
    }

    fn notify(&self, _title: &str, _body: &str) -> Result<(), &'static str> {
        Ok(())
    }
}

#[test]
fn the_browser_opens_when_there_is_no_window() {
    let stranger = Stranger::start(STRANGER_ANSWERS[1]);
    let url = format!("http://127.0.0.1:{}/?token=PERM", stranger.port);
    let browser = Browser::default();
    let got = open_page_in(&browser, &url, |_| false);
    assert_eq!(got, Ok(()));
    let opened = browser.0.lock().unwrap().clone();
    assert_eq!(opened, [format!("http://127.0.0.1:{}/", stranger.port)]);
}
