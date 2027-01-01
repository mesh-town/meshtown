//! Polling the node state: the summary of all networks (`GET /api/overview`).

use std::path::Path;

use super::api::{fetch_reply, NodeRequest};
use crate::tray::app::local_api::{node_page_answers, ApiError, Reply};

/// The state reply for `enter` and the views: the summary of all networks. When the proof fails, a request
/// without a token finds out whether the program on the port is a node (`OtherNode`).
pub(super) async fn fetch_node_reply(port: u16, token_path: &Path) -> Result<Reply, ApiError> {
    let reply = fetch_reply(port, token_path, NodeRequest::Overview, None).await;
    match reply {
        Err(ApiError::NotProven) if node_page_answers(port).await => Err(ApiError::OtherNode),
        other => other,
    }
}

#[cfg(test)]
#[path = "overview_poll_tests.rs"]
mod tests;
