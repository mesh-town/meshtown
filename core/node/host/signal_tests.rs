//! Tests of the host stop task and the internal stop request.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::*;

#[tokio::test]
async fn request_stop_wakes_host_task() {
    clear_stop_request();
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let task = spawn_stop_signal(move || {
        seen.fetch_add(1, Ordering::SeqCst);
    });
    request_stop();
    tokio::time::timeout(Duration::from_secs(3), task)
        .await
        .expect("the host task ends")
        .expect("the host task does not panic");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    clear_stop_request();
}
