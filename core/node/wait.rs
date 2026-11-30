//! Bounded polling: waits for a condition to turn false, step by step.

use std::time::Duration;

/// Polls `still_waiting` every `step` while it holds; `false` when it still holds after `limit`.
pub(crate) async fn wait_while(
    limit: Duration,
    step: Duration,
    mut still_waiting: impl FnMut() -> bool,
) -> bool {
    let done = async {
        while still_waiting() {
            tokio::time::sleep(step).await;
        }
    };
    tokio::time::timeout(limit, done).await.is_ok()
}
