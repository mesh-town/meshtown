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
    let (_closed_tx, closed) = watch::channel(false);
    announce(state_tx, closed, || {
        calls.set(calls.get() + 1);
        async { Err(DhtError::Destroyed) }
    })
    .await;
    let outcome = state_rx.borrow().clone();
    let text = outcome.unwrap().unwrap_err();
    assert!(!text.contains("did not finish"), "{text}");
    assert_eq!(calls.get(), 1);
}

/// Runs `announce` over a `listen` that fails `failures` times, then succeeds; returns the call times.
async fn background(failures: usize, closed: watch::Receiver<bool>) -> Vec<Duration> {
    let (state_tx, _state_rx) = watch::channel(None);
    let began = Instant::now();
    let calls = std::cell::RefCell::new(Vec::new());
    announce(state_tx, closed, || {
        calls.borrow_mut().push(began.elapsed());
        let ok = calls.borrow().len() > failures;
        async move {
            match ok {
                true => Ok(()),
                false => Err(DhtError::Backend("x".into())),
            }
        }
    })
    .await;
    calls.into_inner()
}

#[tokio::test(start_paused = true)]
async fn background_announce_retries_after_failure() {
    let (state_tx, mut state_rx) = watch::channel(None);
    let (_closed_tx, closed) = watch::channel(false);
    let began = Instant::now();
    let seen = crate::transport::net::task_label::spawn(async move {
        let mut seen = Vec::new();
        while state_rx.changed().await.is_ok() {
            let ok = state_rx.borrow_and_update().as_ref().map(Result::is_ok);
            seen.push((ok, began.elapsed()));
        }
        seen
    });
    let mut calls = 0;
    announce(state_tx, closed, || {
        calls += 1;
        let ok = calls == 2;
        async move {
            match ok {
                true => Ok(()),
                false => Err(DhtError::Backend("x".into())),
            }
        }
    })
    .await;
    let seen = seen.await.unwrap();
    assert_eq!(
        seen,
        vec![(Some(false), Duration::ZERO), (Some(true), RETRY_PAUSE)]
    );
    assert_eq!(RETRY_PAUSE, Duration::from_secs(15));
}

#[tokio::test(start_paused = true)]
async fn background_announce_stops_on_close() {
    let (closed_tx, closed) = watch::channel(false);
    let began = Instant::now();
    crate::transport::net::task_label::spawn(async move {
        sleep(Duration::from_secs(5)).await;
        closed_tx.send_replace(true);
        std::future::pending::<()>().await;
    });
    let calls = background(9, closed).await;
    assert_eq!(calls.len(), 1);
    assert_eq!(began.elapsed(), Duration::from_secs(5));
}

#[tokio::test(start_paused = true)]
async fn background_announce_stops_when_transport_is_dropped() {
    let (closed_tx, closed) = watch::channel(false);
    let began = Instant::now();
    crate::transport::net::task_label::spawn(async move {
        sleep(Duration::from_secs(4)).await;
        drop(closed_tx);
    });
    let calls = background(9, closed).await;
    assert_eq!(calls.len(), 1);
    assert_eq!(began.elapsed(), Duration::from_secs(4));
}

#[tokio::test(start_paused = true)]
async fn close_does_not_drop_a_started_listen() {
    let (state_tx, state_rx) = watch::channel(None);
    let (closed_tx, closed) = watch::channel(false);
    let began = Instant::now();
    closed_tx.send_replace(true);
    announce(state_tx, closed, || async {
        sleep(Duration::from_secs(5)).await;
        Err(DhtError::Backend("x".into()))
    })
    .await;
    assert_eq!(began.elapsed(), Duration::from_secs(5));
    assert!(state_rx.borrow().as_ref().unwrap().is_err());
}

#[tokio::test(start_paused = true)]
async fn destroyed_ends_it() {
    let (state_tx, _state_rx) = watch::channel(None);
    let (_closed_tx, closed) = watch::channel(false);
    let began = Instant::now();
    let mut calls = 0;
    announce(state_tx, closed, || {
        calls += 1;
        async { Err(DhtError::Destroyed) }
    })
    .await;
    assert_eq!(calls, 1);
    assert_eq!(began.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn slow_announce_is_said() {
    let before = crate::node::output::log_summary(0).last_seq;
    let (_closed_tx, closed) = watch::channel(false);
    background(2, closed).await;
    let page = crate::node::output::log_page(before, usize::MAX);
    let said = "announced in the DHT after 30 s";
    assert!(page.lines.iter().any(|l| l.text == said));
}

#[test]
fn fast_announce_is_not_said() {
    assert_eq!(slow_line(Duration::from_secs(3)), None);
    let slow = slow_line(Duration::from_secs(4));
    assert_eq!(slow.unwrap(), "announced in the DHT after 4 s");
}
