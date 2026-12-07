use std::sync::atomic::Ordering;
use std::time::Duration;

use super::orphan_tests::{blocked, click_on_and_wait_for_prompt, until};

#[tokio::test]
async fn wish_off_during_start_cancels_prompt() {
    let b = blocked("cancel-prompt");
    click_on_and_wait_for_prompt(&b).await;
    assert_eq!(b.ctl.elevate.prompts.load(Ordering::SeqCst), 0);
    b.handle.wish(false);
    until(|| b.ctl.elevate.prompts.load(Ordering::SeqCst) > 0).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(b.ctl.elevate.prompts.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn wish_off_when_on_does_not_cancel() {
    let b = blocked("no-cancel-when-on");
    click_on_and_wait_for_prompt(&b).await;
    b.release.send(()).unwrap();
    until(|| matches!(b.ctl.status(), super::TunnelStatus::On { .. })).await;
    b.handle.wish(false);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(b.ctl.elevate.prompts.load(Ordering::SeqCst), 0);
}
