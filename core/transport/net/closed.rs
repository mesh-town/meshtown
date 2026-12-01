//! Waiting for a connection's `closed` flag.

use tokio::sync::watch;

/// Returns once the flag turns `true` (or its sender is gone). Does not hold the reference to the value any further.
pub(crate) async fn wait_until_closed(rx: &mut watch::Receiver<bool>) {
    let _ = rx.wait_for(|c| *c).await;
}
