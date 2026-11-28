use super::*;
use std::cell::Cell;

async fn run(
    ok_on: Option<u32>,
    err: fn() -> DhtError,
    closing: bool,
) -> (Result<(), DhtError>, u32) {
    let calls = Cell::new(0);
    let res = listen_retrying(
        || {
            calls.set(calls.get() + 1);
            let done = ok_on == Some(calls.get());
            async move {
                match done {
                    true => Ok(()),
                    false => Err(err()),
                }
            }
        },
        || closing,
    )
    .await;
    (res, calls.get())
}

#[tokio::test(start_paused = true)]
async fn listen_retries_while_suspended() {
    let (res, calls) = run(Some(3), suspended, false).await;
    assert!(res.is_ok());
    assert_eq!(calls, 3);
}

#[tokio::test(start_paused = true)]
async fn listen_gives_up_after_limit() {
    let (res, calls) = run(None, suspended, false).await;
    assert!(is_suspended(&res.unwrap_err()));
    assert_eq!(calls, LISTEN_TRIES);
}

#[tokio::test(start_paused = true)]
async fn listen_other_error_is_final() {
    let (res, calls) = run(None, || DhtError::Backend("x".into()), false).await;
    assert!(matches!(res, Err(DhtError::Backend(_))));
    assert_eq!(calls, 1);
}

#[tokio::test(start_paused = true)]
async fn listen_retries_destroyed_while_open() {
    let (res, calls) = run(Some(3), || DhtError::Destroyed, false).await;
    assert!(res.is_ok());
    assert_eq!(calls, 3);
}

#[tokio::test(start_paused = true)]
async fn listen_destroyed_final_when_closing() {
    let (res, calls) = run(None, || DhtError::Destroyed, true).await;
    assert!(matches!(res, Err(DhtError::Destroyed)));
    assert_eq!(calls, 1);
}

#[tokio::test(start_paused = true)]
async fn listen_deadline_reports_hang() {
    let calls = Cell::new(0);
    let res = listen_with_deadline(
        LISTEN_DEADLINE,
        || {
            calls.set(calls.get() + 1);
            std::future::pending()
        },
        || false,
    )
    .await;
    assert!(res.unwrap_err().contains("did not finish"));
    assert_eq!(calls.get(), 1);
}

#[tokio::test(start_paused = true)]
async fn listen_deadline_not_hit_on_retries() {
    let calls = Cell::new(0);
    let res = listen_with_deadline(
        LISTEN_DEADLINE,
        || {
            calls.set(calls.get() + 1);
            let done = calls.get() == 6;
            async move {
                match done {
                    true => Ok(()),
                    false => Err(suspended()),
                }
            }
        },
        || false,
    )
    .await;
    assert!(res.is_ok());
    assert_eq!(calls.get(), 6);
}

#[tokio::test(start_paused = true)]
async fn announce_stops_retrying_destroyed_once_closed() {
    let (close_tx, close_rx) = watch::channel(false);
    let (state_tx, state_rx) = watch::channel(None);
    let calls = Cell::new(0);
    announce(
        state_tx,
        || {
            calls.set(calls.get() + 1);
            let n = calls.get();
            if n == 2 {
                close_tx.send_replace(true);
            }
            async move {
                match n {
                    3 => Ok(()),
                    _ => Err(DhtError::Destroyed),
                }
            }
        },
        close_rx,
    )
    .await;
    let outcome = state_rx.borrow().clone();
    let text = outcome.unwrap().unwrap_err();
    assert!(!text.contains("did not finish"), "{text}");
    assert_eq!(calls.get(), 2);
}

#[tokio::test(start_paused = true)]
async fn suspended_limit_comes_before_deadline() {
    let calls = Cell::new(0);
    let res = listen_with_deadline(
        LISTEN_DEADLINE,
        || {
            calls.set(calls.get() + 1);
            async { Err(suspended()) }
        },
        || false,
    )
    .await;
    assert!(!res.unwrap_err().contains("did not finish"));
    assert_eq!(calls.get(), LISTEN_TRIES);
}
