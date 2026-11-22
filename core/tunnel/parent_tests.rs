use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::parent::{pid_alive, watch};

const FAST: Duration = Duration::from_millis(10);

#[tokio::test]
async fn parent_gone_triggers_stop() {
    let stop = CancellationToken::new();
    tokio::time::timeout(
        Duration::from_secs(5),
        watch(7, stop.clone(), FAST, |_| false),
    )
    .await
    .expect("the watch ends when the parent is gone");
    assert!(stop.is_cancelled());
}

#[tokio::test]
async fn parent_alive_keeps_running() {
    let stop = CancellationToken::new();
    let ended = tokio::time::timeout(
        Duration::from_millis(200),
        watch(7, stop.clone(), FAST, |_| true),
    )
    .await;
    assert!(
        ended.is_err(),
        "the watch keeps going while the parent lives"
    );
    assert!(!stop.is_cancelled());
}

#[test]
fn own_pid_is_alive() {
    assert!(pid_alive(std::process::id()));
}
