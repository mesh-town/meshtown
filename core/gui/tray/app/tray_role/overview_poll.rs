//! Polling the node state: the summary of all networks (`GET /api/overview`).

use std::path::Path;

use super::api::{fetch_reply, NodeRequest};
use crate::gui::tray::app::local_api::{ApiError, Reply};

/// The state reply for `enter` and the views: the summary of all networks.
pub(super) async fn fetch_node_reply(port: u16, token_path: &Path) -> Result<Reply, ApiError> {
    fetch_reply(port, token_path, NodeRequest::Overview, None).await
}

#[cfg(test)]
#[path = "overview_poll_tests.rs"]
mod tests;
