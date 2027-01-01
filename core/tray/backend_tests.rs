use super::*;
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
