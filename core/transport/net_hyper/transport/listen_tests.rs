use super::*;
use std::cell::Cell;

async fn run(ok_on: Option<u32>, err: fn() -> DhtError) -> (Result<(), DhtError>, u32) {
    let calls = Cell::new(0);
    let res = listen_retrying(|| {
        calls.set(calls.get() + 1);
        let done = ok_on == Some(calls.get());
        async move {
            match done {
                true => Ok(()),
                false => Err(err()),
            }
        }
    })
    .await;
    (res, calls.get())
}

#[tokio::test(start_paused = true)]
async fn listen_retries_while_suspended() {
    let (res, calls) = run(Some(3), suspended).await;
    assert!(res.is_ok());
    assert_eq!(calls, 3);
}

#[tokio::test(start_paused = true)]
async fn listen_gives_up_after_limit() {
    let (res, calls) = run(None, suspended).await;
    assert!(is_suspended(&res.unwrap_err()));
    assert_eq!(calls, LISTEN_TRIES);
}

#[tokio::test(start_paused = true)]
async fn listen_other_error_is_final() {
    let (res, calls) = run(None, || DhtError::Backend("x".into())).await;
    assert!(matches!(res, Err(DhtError::Backend(_))));
    assert_eq!(calls, 1);
}

#[tokio::test(start_paused = true)]
async fn listen_deadline_reports_hang() {
    let calls = Cell::new(0);
    let res = listen_with_deadline(LISTEN_DEADLINE, || {
        calls.set(calls.get() + 1);
        std::future::pending()
    })
    .await;
    assert!(res.unwrap_err().contains("did not finish"));
    assert_eq!(calls.get(), 1);
}

#[tokio::test(start_paused = true)]
async fn listen_deadline_not_hit_on_retries() {
    let calls = Cell::new(0);
    let res = listen_with_deadline(LISTEN_DEADLINE, || {
        calls.set(calls.get() + 1);
        let done = calls.get() == 6;
        async move {
            match done {
                true => Ok(()),
                false => Err(suspended()),
            }
        }
    })
    .await;
    assert!(res.is_ok());
    assert_eq!(calls.get(), 6);
}

#[tokio::test(start_paused = true)]
async fn suspended_limit_comes_before_deadline() {
    let calls = Cell::new(0);
    let res = listen_with_deadline(LISTEN_DEADLINE, || {
        calls.set(calls.get() + 1);
        async { Err(suspended()) }
    })
    .await;
    assert!(!res.unwrap_err().contains("did not finish"));
    assert_eq!(calls.get(), LISTEN_TRIES);
}

#[tokio::test(start_paused = true)]
async fn listen_destroyed_is_final() {
    let before = tokio::time::Instant::now();
    let (res, calls) = run(None, || DhtError::Destroyed).await;
    assert!(matches!(res, Err(DhtError::Destroyed)));
    assert_eq!(calls, 1);
    assert_eq!(tokio::time::Instant::now(), before);
}

#[tokio::test(start_paused = true)]
async fn announce_destroyed_publishes_at_once() {
    let (state_tx, state_rx) = watch::channel(None);
    let calls = Cell::new(0);
    announce(state_tx, || {
        calls.set(calls.get() + 1);
        async { Err(DhtError::Destroyed) }
    })
    .await;
    let outcome = state_rx.borrow().clone();
    let text = outcome.unwrap().unwrap_err();
    assert!(!text.contains("did not finish"), "{text}");
    assert_eq!(calls.get(), 1);
}
