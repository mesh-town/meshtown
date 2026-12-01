//! Tests of polling the node: one summary request per call, other statuses as they are, the retry on 401.

use super::*;
use crate::gui::tray::app::local_api::stub_node::{friends, overview_json, StubNode};
use crate::gui::tray::app::local_api::tests::{temp_dir, FAKE_TOKEN};
use serde_json::json;

mod fetch_node_reply {
    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn summary_answer_is_returned_without_asking_the_state() {
        // given
        let fx = setup().await;
        fx.node
            .reply("GET", OVERVIEW, 200, &overview_json(&[friends()]));

        // when
        let reply = fx.fetch().await;

        // then
        assert!(
            matches!(&reply, Ok(Reply::Ok(v)) if v["nets"].is_array()),
            "{reply:?}"
        );
        assert_eq!(fx.asked(), (1, 0));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn other_statuses_are_returned_as_they_are() {
        // given
        let fx = setup().await;
        fx.node
            .reply("GET", OVERVIEW, 500, &json!({ "error": "boom" }));

        // when
        let first = fx.fetch().await;

        // then
        assert!(matches!(first, Ok(Reply::OtherStatus(500))));
        assert_eq!(fx.asked(), (1, 0));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn rejected_token_is_retried_once() {
        // given
        let fx = setup().await;
        fx.node
            .reply_once("GET", OVERVIEW, 401, &json!({ "error": "bad_token" }));
        fx.node
            .reply("GET", OVERVIEW, 200, &overview_json(&[friends()]));

        // when
        let reply = fx.fetch().await;

        // then
        assert!(matches!(reply, Ok(Reply::Ok(_))));
        assert_eq!(fx.asked(), (2, 0));
    }
}

const OVERVIEW: &str = "/api/overview";
const STATE: &str = "/api/state";

struct Fixture {
    node: StubNode,
    dir: std::path::PathBuf,
}

/// A stub node without replies and a token file.
async fn setup() -> Fixture {
    let node = StubNode::start().await;
    let dir = temp_dir("overview-poll");
    std::fs::write(dir.join("web-token"), FAKE_TOKEN).expect("write the token file");
    Fixture { node, dir }
}

impl Fixture {
    fn token_path(&self) -> std::path::PathBuf {
        self.dir.join("web-token")
    }

    /// How many requests the stub got: (summary, state).
    fn asked(&self) -> (usize, usize) {
        (
            self.node.count("GET", OVERVIEW),
            self.node.count("GET", STATE),
        )
    }

    async fn fetch(&self) -> Result<Reply, ApiError> {
        fetch_node_reply(self.node.port(), &self.token_path()).await
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
