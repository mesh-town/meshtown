use super::restart_on_gate_change;
use crate::transport::net::error::{NetError, NetResult};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{oneshot, watch};
use tokio::time::{sleep, Instant};

fn counter() -> Arc<AtomicUsize> {
    Arc::new(AtomicUsize::new(0))
}

#[tokio::test(start_paused = true)]
async fn unchanged_gate_returns_the_attempt() {
    let (_tx, rx) = watch::channel(true);
    let calls = counter();
    let c = calls.clone();
    let out = restart_on_gate_change(rx.clone(), move || {
        c.fetch_add(1, Ordering::SeqCst);
        async { Ok::<_, NetError>(7) }
    })
    .await;
    assert_eq!(out.unwrap(), 7);
    let c = calls.clone();
    let out: NetResult<u8> = restart_on_gate_change(rx, move || {
        c.fetch_add(1, Ordering::SeqCst);
        async { Err(NetError::NoRoute) }
    })
    .await;
    assert!(matches!(out, Err(NetError::NoRoute)));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn hold_drops_the_attempt_and_redials_after_open() {
    let (tx, rx) = watch::channel(true);
    let calls = counter();
    let c = calls.clone();
    let start = Instant::now();
    let task = crate::transport::net::task_label::spawn(restart_on_gate_change(rx, move || {
        let n = c.fetch_add(1, Ordering::SeqCst);
        async move {
            if n == 0 {
                std::future::pending::<()>().await;
            }
            Ok::<_, NetError>(n)
        }
    }));
    sleep(Duration::from_secs(1)).await;
    tx.send(false).unwrap();
    sleep(Duration::from_secs(3)).await;
    tx.send(true).unwrap();
    assert_eq!(task.await.unwrap().unwrap(), 1);
    assert_eq!(start.elapsed(), Duration::from_secs(4));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn no_redial_while_the_gate_is_held() {
    let (tx, rx) = watch::channel(true);
    let calls = counter();
    let c = calls.clone();
    let task = crate::transport::net::task_label::spawn(restart_on_gate_change(rx, move || {
        let n = c.fetch_add(1, Ordering::SeqCst);
        async move {
            std::future::pending::<()>().await;
            Ok::<_, NetError>(n)
        }
    }));
    sleep(Duration::from_millis(1000)).await;
    tx.send(false).unwrap();
    sleep(Duration::from_millis(2900)).await;
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(!task.is_finished());
    task.abort();
}

#[tokio::test(start_paused = true)]
async fn hold_and_open_between_polls_still_redials() {
    let (tx, rx) = watch::channel(true);
    let calls = counter();
    let c = calls.clone();
    let task = crate::transport::net::task_label::spawn(restart_on_gate_change(rx, move || {
        let n = c.fetch_add(1, Ordering::SeqCst);
        async move {
            if n == 0 {
                std::future::pending::<()>().await;
            }
            Ok::<_, NetError>(n)
        }
    }));
    sleep(Duration::from_secs(1)).await;
    tx.send(false).unwrap();
    tx.send(true).unwrap();
    assert_eq!(task.await.unwrap().unwrap(), 1);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn error_together_with_hold_is_not_returned() {
    let (tx, rx) = watch::channel(true);
    let (fail, failed) = oneshot::channel::<()>();
    let failed = Arc::new(std::sync::Mutex::new(Some(failed)));
    let calls = counter();
    let c = calls.clone();
    let task = crate::transport::net::task_label::spawn(restart_on_gate_change(rx, move || {
        let n = c.fetch_add(1, Ordering::SeqCst);
        let failed = failed.lock().unwrap().take();
        async move {
            if let Some(failed) = failed {
                let _ = failed.await;
                return Err(NetError::NoRoute);
            }
            Ok::<_, NetError>(n)
        }
    }));
    sleep(Duration::from_millis(100)).await;
    tx.send(false).unwrap();
    fail.send(()).unwrap();
    sleep(Duration::from_secs(1)).await;
    tx.send(true).unwrap();
    assert_eq!(task.await.unwrap().unwrap(), 1);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn dropped_gate_lets_the_attempt_finish() {
    let (tx, rx) = watch::channel(true);
    let calls = counter();
    let c = calls.clone();
    let task = crate::transport::net::task_label::spawn(restart_on_gate_change(rx, move || {
        c.fetch_add(1, Ordering::SeqCst);
        async {
            sleep(Duration::from_secs(2)).await;
            Ok::<_, NetError>(9)
        }
    }));
    sleep(Duration::from_millis(500)).await;
    drop(tx);
    assert_eq!(task.await.unwrap().unwrap(), 9);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn closed_gate_delays_the_first_attempt() {
    let (tx, rx) = watch::channel(false);
    let calls = counter();
    let c = calls.clone();
    let start = Instant::now();
    let first_at = Arc::new(std::sync::Mutex::new(None));
    let f = first_at.clone();
    let task = crate::transport::net::task_label::spawn(restart_on_gate_change(rx, move || {
        c.fetch_add(1, Ordering::SeqCst);
        *f.lock().unwrap() = Some(start.elapsed());
        async { Ok::<_, NetError>(()) }
    }));
    sleep(Duration::from_secs(2)).await;
    tx.send(true).unwrap();
    task.await.unwrap().unwrap();
    assert_eq!(*first_at.lock().unwrap(), Some(Duration::from_secs(2)));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
