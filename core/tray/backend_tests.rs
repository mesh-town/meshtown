use std::time::Duration;

use super::*;
use crate::tray::app::local_api::tests::{start_fake, temp_dir, FAKE_TOKEN};
use crate::tray::core::Core;
use crate::tray::test_tray::via_of;
use crate::tray::window_child::tests::host;
use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};

#[test]
fn a_stranger_opens_nothing() {
    let stranger = Stranger::start(STRANGER_ANSWERS[1]);
    let url = format!("http://127.0.0.1:{}/?token=PERM", stranger.port);
    let (window, shared) = host(true, false);
    let browser = Browser::default();
    let got = open_page_in(&browser, &url, &window);
    assert_eq!(got, Err(PageError::NotProven));
    assert!(!stranger.saw("PERM"));
    assert!(shared.lock().unwrap().lines.is_empty(), "the window opened");
    assert!(browser.0.lock().unwrap().is_empty(), "the browser opened");
}

/// The one-time token of an address: only a proven node that gave a link puts it there.
fn assert_one_time_link(port: u16, url: &str) {
    assert!(!url.contains(FAKE_TOKEN), "the permanent token");
    assert!(url.starts_with(&format!("http://127.0.0.1:{port}/?token=")));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_switched_off_window_asks_for_no_link() {
    let dir = temp_dir("window-off");
    let (handle, _node) = start_fake(0, &dir).await;
    let port = handle.shared.port();
    let url = format!("http://127.0.0.1:{port}/?token={FAKE_TOKEN}");
    crate::node::output::spawn_blocking(move || {
        let (window, shared) = host(false, false);
        let browser = Browser::default();
        open_page_in(&browser, &url, &window).unwrap();
        open_page_in(&browser, &url, &window).unwrap();
        assert_eq!(shared.lock().unwrap().spawns, 1);
        let opened = browser.0.lock().unwrap().clone();
        assert_eq!(opened.len(), 2);
        assert_eq!(via_of(port, &opened[1]), "temp", "a link for the browser");
    })
    .await
    .unwrap();
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_browser_that_does_not_open_gives_its_reason() {
    let dir = temp_dir("browser-fails");
    let (handle, _node) = start_fake(0, &dir).await;
    let port = handle.shared.port();
    let url = format!("http://127.0.0.1:{port}/?token={FAKE_TOKEN}");
    crate::node::output::spawn_blocking(move || {
        let (window, _shared) = host(false, false);
        let got = open_page_in(&NoBrowser, &url, &window);
        assert_eq!(got, Err(PageError::Browser("no browser".to_string())));
    })
    .await
    .unwrap();
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_browser_gets_no_address_of_a_stranger() {
    let stranger = Stranger::start(STRANGER_ANSWERS[1]);
    let url = format!("http://127.0.0.1:{}/?token=PERM", stranger.port);
    let (window, _shared) = host(false, false);
    // Only a window that is off leaves the proof to the browser address.
    window.close();
    let browser = Browser::default();
    let got = open_page_in(&browser, &url, &window);
    assert_eq!(got, Err(PageError::NotProven));
    assert!(stranger.connections() > 0);
    assert!(browser.0.lock().unwrap().is_empty());
    assert!(!stranger.saw("PERM"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_window_gets_the_window_link() {
    let dir = temp_dir("open-window");
    let (handle, _node) = start_fake(0, &dir).await;
    let port = handle.shared.port();
    let url = format!("http://127.0.0.1:{port}/?token={FAKE_TOKEN}");
    let (window, shared) = host(true, false);
    crate::node::output::spawn_blocking(move || {
        let browser = Browser::default();
        open_page_in(&browser, &url, &window).unwrap();
        assert!(browser.0.lock().unwrap().is_empty(), "the browser opened");
        let lines = shared.lock().unwrap().lines.clone();
        assert!(lines.len() == 1 && lines[0].starts_with("open http://"));
        assert_eq!(via_of(port, &lines[0]), "token");
    })
    .await
    .unwrap();
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(&dir);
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

#[tokio::test(flavor = "multi_thread")]
async fn the_browser_opens_when_there_is_no_window() {
    let dir = temp_dir("open-browser");
    let (handle, _node) = start_fake(0, &dir).await;
    let port = handle.shared.port();
    let url = format!("http://127.0.0.1:{port}/?token={FAKE_TOKEN}");
    crate::node::output::spawn_blocking(move || {
        let (window, _shared) = host(false, false);
        let browser = Browser::default();
        assert_eq!(open_page_in(&browser, &url, &window), Ok(()));
        let opened = browser.0.lock().unwrap().clone();
        assert_eq!(opened.len(), 1);
        assert_one_time_link(port, &opened[0]);
    })
    .await
    .unwrap();
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(&dir);
}

/// A backend whose browser does not start.
struct NoBrowser;

impl TrayBackend for NoBrowser {
    fn run(&self, _core: Core) -> ! {
        unreachable!("tests never start the event loop")
    }

    fn wake(&self) {}

    fn open_url(&self, _url: &str) -> Result<(), String> {
        Err("no browser".to_string())
    }

    fn copy_to_clipboard(&self, _text: &str) -> Result<(), &'static str> {
        Ok(())
    }

    fn notify(&self, _title: &str, _body: &str) -> Result<(), &'static str> {
        Ok(())
    }
}
