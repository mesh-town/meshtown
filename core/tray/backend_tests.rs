use super::*;
use crate::tray::core::Core;
use crate::tray::test_tray::TEST_TRAY;
use crate::tray::window_child::tests::host;
use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};

#[test]
fn the_window_of_a_stranger_gets_no_token() {
    let stranger = Stranger::start(STRANGER_ANSWERS[1]);
    let url = format!("http://127.0.0.1:{}/?token=PERM", stranger.port);
    let (window, shared) = host(true, false);
    let got = open_page_in(&TEST_TRAY, &url, &window);
    assert_eq!(got, Ok(()));
    let want = format!("open http://127.0.0.1:{}/", stranger.port);
    assert_eq!(shared.lock().unwrap().lines, [want]);
}

#[test]
fn a_switched_off_window_asks_for_no_link() {
    let stranger = Stranger::start(STRANGER_ANSWERS[1]);
    let url = format!("http://127.0.0.1:{}/?token=PERM", stranger.port);
    let (window, _shared) = host(false, false);
    let browser = Browser::default();
    open_page_in(&browser, &url, &window).unwrap();
    let after_first = stranger.connections();
    assert_eq!(
        after_first, 2,
        "a link for the window and one for the browser"
    );
    open_page_in(&browser, &url, &window).unwrap();
    assert!(!stranger.saw("PERM"));
    assert_eq!(
        stranger.connections(),
        after_first + 1,
        "only the browser asks"
    );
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
    let (window, _shared) = host(false, false);
    let got = open_page_in(&browser, &url, &window);
    assert_eq!(got, Ok(()));
    let opened = browser.0.lock().unwrap().clone();
    assert_eq!(opened, [format!("http://127.0.0.1:{}/", stranger.port)]);
}
