use super::*;
use crate::tray::app::local_api::tests::FAKE_TOKEN;
use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};

#[tokio::test(flavor = "multi_thread")]
async fn tray_sends_no_token_to_a_stranger() {
    for answer in STRANGER_ANSWERS {
        let stranger = Stranger::start(answer);
        let port = stranger.port;
        let replies = [
            get_state(port, FAKE_TOKEN).await,
            post_stop(port, FAKE_TOKEN).await,
            put_config(port, FAKE_TOKEN, None, b"{}").await,
        ];
        for reply in replies {
            assert!(
                matches!(reply, Err(ApiError::NotProven)),
                "{answer}: {reply:?}"
            );
        }
        assert_eq!(stranger.connections(), 3, "{answer}");
        assert!(!stranger.saw(FAKE_TOKEN), "{answer}");
    }
}
