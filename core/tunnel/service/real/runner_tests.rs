use std::sync::{Arc, Mutex};

use super::*;

type Log = Arc<Mutex<Vec<&'static str>>>;

fn note(log: &Log, what: &'static str) {
    log.lock().unwrap().push(what);
}

async fn start(stop_ok: bool, iface_ok: bool) -> (anyhow::Result<String>, Vec<&'static str>) {
    let log = Log::default();
    let (a, b, c) = (log.clone(), log.clone(), log.clone());
    let result = take_over(
        move || {
            note(&a, "stop");
            anyhow::ensure!(stop_ok, "still running");
            Ok(())
        },
        async move {
            note(&b, "iface");
            anyhow::ensure!(iface_ok, "no network");
            Ok("en0".to_string())
        },
        move || note(&c, "rehold"),
    )
    .await;
    let calls = log.lock().unwrap().clone();
    (result, calls)
}

#[tokio::test(flavor = "multi_thread")]
async fn take_over_stops_hold_before_iface() {
    let (result, calls) = start(true, true).await;
    assert_eq!(result.unwrap(), "en0");
    assert_eq!(calls, ["stop", "iface"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn take_over_reholds_when_hold_does_not_stop() {
    let (result, calls) = start(false, true).await;
    assert!(result.unwrap_err().to_string().contains("still running"));
    assert_eq!(calls, ["stop", "rehold"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn take_over_reholds_without_network() {
    let (result, calls) = start(true, false).await;
    assert!(result.is_err());
    assert_eq!(calls, ["stop", "iface", "rehold"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn refresh_reclaims_before_reading_iface() {
    let log = Log::default();
    let (a, b) = (log.clone(), log.clone());
    let got = refresh_with(
        move || {
            note(&a, "reclaim");
            true
        },
        async move {
            note(&b, "iface");
            "en0".to_string()
        },
    )
    .await;
    assert_eq!(got, "en0");
    assert_eq!(*log.lock().unwrap(), ["reclaim", "iface"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn wind_down_restores_then_ensures_default() {
    let log = Log::default();
    let (a, b) = (log.clone(), log.clone());
    wind_down(move || note(&a, "restore"), move || note(&b, "ensure")).await;
    assert_eq!(*log.lock().unwrap(), ["restore", "ensure"]);
}

/// A tunnel that ends once `ready` has been called.
async fn tunnel_after_ready(log: Log) -> anyhow::Result<()> {
    while !log.lock().unwrap().contains(&"ready") {
        tokio::task::yield_now().await;
    }
    Ok(())
}

async fn serve(routes_up: bool) -> Vec<&'static str> {
    let log = Log::default();
    let (a, b, c) = (log.clone(), log.clone(), log.clone());
    serve_with(
        tunnel_after_ready(log.clone()),
        async move {
            note(&a, "routes");
            routes_up
        },
        &CancellationToken::new(),
        move || note(&b, "wall"),
        move || note(&c, "ready"),
    )
    .await
    .unwrap();
    let calls = log.lock().unwrap().clone();
    calls
}

#[tokio::test(flavor = "multi_thread")]
async fn wall_opens_after_routes_before_ready() {
    assert_eq!(serve(true).await, ["routes", "wall", "ready"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn late_routes_still_open_and_ready() {
    assert_eq!(serve(false).await, ["routes", "wall", "ready"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn tunnel_end_before_routes_keeps_wall() {
    let log = Log::default();
    let (a, b) = (log.clone(), log.clone());
    let result = serve_with(
        async { Err(anyhow::anyhow!("tunnel ended")) },
        std::future::pending::<bool>(),
        &CancellationToken::new(),
        move || note(&a, "wall"),
        move || note(&b, "ready"),
    )
    .await;
    assert!(result.unwrap_err().to_string().contains("tunnel ended"));
    assert!(log.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn stopped_start_keeps_wall() {
    let log = Log::default();
    let (a, b) = (log.clone(), log.clone());
    let stop = CancellationToken::new();
    stop.cancel();
    serve_with(
        tunnel_after_ready(log.clone()),
        async { true },
        &stop,
        move || note(&a, "wall"),
        move || note(&b, "ready"),
    )
    .await
    .unwrap();
    assert_eq!(*log.lock().unwrap(), ["ready"]);
}

/// A tunnel that waits for its own token, then notes that it is down.
async fn tunnel_down_on_token(own: CancellationToken, log: Log) -> anyhow::Result<()> {
    own.cancelled().await;
    note(&log, "tunnel down");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_shuts_wall_before_tunnel_ends() {
    let log = Log::default();
    let (a, b) = (log.clone(), log.clone());
    let stop = CancellationToken::new();
    stop.cancel();
    let seen = Arc::new(Mutex::new(None::<CancellationToken>));
    let slot = seen.clone();
    wall_first(
        move |own| {
            *slot.lock().unwrap() = Some(own.clone());
            tunnel_down_on_token(own, a)
        },
        &stop,
        || {
            let own = seen.lock().unwrap().clone().unwrap();
            assert!(!own.is_cancelled());
            note(&b, "shut");
        },
    )
    .await
    .unwrap();
    assert_eq!(*log.lock().unwrap(), ["shut", "tunnel down"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn tunnel_end_by_itself_does_not_shut() {
    let log = Log::default();
    let a = log.clone();
    let result = wall_first(
        |_| async { Err(anyhow::anyhow!("died")) },
        &CancellationToken::new(),
        move || note(&a, "shut"),
    )
    .await;
    assert!(result.unwrap_err().to_string().contains("died"));
    assert!(log.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn tunnel_outcome_after_stop_is_returned() {
    let stop = CancellationToken::new();
    stop.cancel();
    let result = wall_first(
        |own| async move {
            own.cancelled().await;
            Err(anyhow::anyhow!("x"))
        },
        &stop,
        || {},
    )
    .await;
    assert_eq!(result.unwrap_err().to_string(), "x");
}

fn record() -> Hold {
    Hold {
        apps: vec!["/bin/app".to_string()],
        paths: vec![],
    }
}

/// Runs `shut_on_stop` and returns the apps that `shut` got, if it ran.
fn shut_with(closing: bool, saved: Option<Hold>, ok: bool) -> Option<Vec<String>> {
    let got = Mutex::new(None);
    shut_on_stop(
        closing,
        || saved,
        |hold| {
            *got.lock().unwrap() = Some(hold.apps.clone());
            anyhow::ensure!(ok, "nft failed");
            Ok(())
        },
    );
    got.into_inner().unwrap()
}

#[test]
fn shut_on_stop_uses_the_record() {
    assert_eq!(
        shut_with(false, Some(record()), true),
        Some(vec!["/bin/app".to_string()])
    );
}

#[test]
fn shut_on_stop_skips_when_closing() {
    assert_eq!(shut_with(true, Some(record()), true), None);
}

#[test]
fn shut_on_stop_skips_without_record() {
    assert_eq!(shut_with(false, None, true), None);
}

#[test]
fn shut_on_stop_keeps_failure_inside() {
    assert!(shut_with(false, Some(record()), false).is_some());
}
