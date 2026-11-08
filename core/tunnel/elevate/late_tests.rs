use std::time::Duration;

use super::{ElevateError, LateRefusal};

async fn resolves(late: &mut LateRefusal) -> bool {
    tokio::time::timeout(Duration::from_secs(1), late.refused())
        .await
        .is_ok()
}

#[tokio::test(start_paused = true)]
async fn late_refusal_delivers_the_error() {
    let (tx, mut late) = LateRefusal::channel();
    tx.send(ElevateError::Refused).unwrap();
    assert!(matches!(late.refused().await, ElevateError::Refused));
}

#[tokio::test(start_paused = true)]
async fn late_refusal_closed_sender_stays_pending() {
    let (tx, mut late) = LateRefusal::channel();
    drop(tx);
    assert!(!resolves(&mut late).await);
}

#[tokio::test(start_paused = true)]
async fn late_refusal_none_stays_pending() {
    assert!(!resolves(&mut LateRefusal::none()).await);
}

#[test]
fn direct_start_has_no_cancel() {
    let direct = LateRefusal::channel().1;
    assert!(!direct.with_cancel_unless_direct(true, || true).cancel());
    let windowed = LateRefusal::channel().1;
    assert!(windowed.with_cancel_unless_direct(false, || true).cancel());
}

#[test]
fn cancel_reports_what_the_closure_says() {
    assert!(!LateRefusal::channel().1.with_cancel(|| false).cancel());
    assert!(LateRefusal::channel().1.with_cancel(|| true).cancel());
    assert!(!LateRefusal::none().cancel());
}
