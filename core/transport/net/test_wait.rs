//! Test helper: polls a condition until it holds, with a deadline.

use std::time::Duration;

/// Polls `cond` every `poll`; fails the test with `what` when it still does not hold after `limit`.
pub(crate) async fn eventually(
    what: &str,
    poll: Duration,
    limit: Duration,
    mut cond: impl FnMut() -> bool,
) {
    let holds = async {
        while !cond() {
            tokio::time::sleep(poll).await;
        }
    };
    let ok = tokio::time::timeout(limit, holds).await.is_ok();
    assert!(ok, "{what}: did not happen within {limit:?}");
}
