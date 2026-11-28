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
    let (res, calls) = run(None, || DhtError::Destroyed).await;
    assert!(matches!(res, Err(DhtError::Destroyed)));
    assert_eq!(calls, 1);
}
