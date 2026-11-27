//! Tests for the hold tunnel loop (`held.rs`): the network, the tunnel and the DNS are stubs; the SOCKS server is real.

use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;

const SHORT: Duration = Duration::from_millis(10);

/// What the stubs saw.
#[derive(Default)]
struct Seen {
    net_asks: AtomicUsize,
    restores: AtomicUsize,
    runs: Mutex<Vec<(SocketAddr, AppList)>>,
}

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mt-held-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn hold(apps: &[&str]) -> Hold {
    let apps = apps.iter().map(|a| a.to_string()).collect();
    Hold {
        apps,
        paths: vec![],
    }
}

/// The stubs: `no_net` answers "no network" first, `fail_first` makes the first run end with an error and
/// `deaf` makes the tunnel ignore the cancel.
fn seams(name: &str, seen: &Arc<Seen>, no_net: usize, fail_first: bool, deaf: bool) -> Arc<Seams> {
    let (net, run, saved) = (seen.clone(), seen.clone(), seen.clone());
    Arc::new(Seams {
        iface: Box::new(move || {
            let asks = net.net_asks.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move { (asks >= no_net).then(|| "lo0".to_string()) })
        }),
        tunnel: Box::new(move |addr, apps, stop| {
            let first = {
                let mut runs = run.runs.lock().unwrap();
                runs.push((addr, apps));
                runs.len() == 1
            };
            Box::pin(async move {
                if deaf {
                    return std::future::pending().await;
                }
                if fail_first && first {
                    return Err(anyhow!("tun2proxy failed"));
                }
                stop.cancelled().await;
                Ok(())
            })
        }),
        backup: Box::new(|| DnsBackup::None),
        restore: Box::new(move |_| {
            saved.restores.fetch_add(1, Ordering::SeqCst);
        }),
        pause: SHORT,
        stop_wait: Duration::from_secs(5),
        dns_file: dir(name).join("dns"),
    })
}

fn wait_for(what: &str, cond: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(5);
    while !cond() {
        assert!(Instant::now() < until, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn run_count(seen: &Seen) -> usize {
    seen.runs.lock().unwrap().len()
}

#[test]
fn runs_until_stop() {
    let seen = Arc::new(Seen::default());
    let seams = seams("runs", &seen, 0, false, false);
    let file = seams.dns_file.clone();
    let state = State::default();
    start_with(&state, seams, &hold(&["a.exe"]));
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    let (addr, list) = seen.runs.lock().unwrap()[0].clone();
    assert_eq!(addr.ip(), std::net::Ipv4Addr::LOCALHOST);
    assert_eq!(list, AppList::parse("a.exe"));
    assert!(TcpStream::connect(addr).is_ok());
    assert!(file.exists());
    stop_with(&state, Duration::from_secs(5)).unwrap();
    assert!(!file.exists());
    assert_eq!(seen.restores.load(Ordering::SeqCst), 0);
    assert!(TcpStream::connect(addr).is_err());
}

#[test]
fn waits_for_route() {
    let seen = Arc::new(Seen::default());
    let state = State::default();
    start_with(&state, seams("route", &seen, 2, false, false), &hold(&[]));
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    assert_eq!(seen.net_asks.load(Ordering::SeqCst), 3);
    stop_with(&state, Duration::from_secs(5)).unwrap();
    assert_eq!(run_count(&seen), 1);
}

#[test]
fn restarts_after_tunnel_error() {
    let seen = Arc::new(Seen::default());
    let state = State::default();
    start_with(&state, seams("error", &seen, 0, true, false), &hold(&[]));
    wait_for("the second run", || run_count(&seen) == 2);
    assert_eq!(seen.restores.load(Ordering::SeqCst), 1);
    stop_with(&state, Duration::from_secs(5)).unwrap();
    assert_eq!(seen.restores.load(Ordering::SeqCst), 1);
}

#[test]
fn same_apps_once_new_apps_restart() {
    let seen = Arc::new(Seen::default());
    let seams = seams("apps", &seen, 0, false, false);
    let state = State::default();
    start_with(&state, seams.clone(), &hold(&["a.exe"]));
    wait_for("the first run", || run_count(&seen) == 1);
    start_with(&state, seams.clone(), &hold(&["a.exe"]));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(run_count(&seen), 1);
    start_with(&state, seams, &hold(&["b.exe"]));
    wait_for("the second run", || run_count(&seen) == 2);
    assert_eq!(seen.runs.lock().unwrap()[1].1, AppList::parse("b.exe"));
    stop_with(&state, Duration::from_secs(5)).unwrap();
    assert!(TcpStream::connect(seen.runs.lock().unwrap()[0].0).is_err());
}

#[test]
fn stop_when_idle_is_ok() {
    assert!(stop_with(&State::default(), SHORT).is_ok());
}

#[test]
fn stop_times_out() {
    let seen = Arc::new(Seen::default());
    let state = State::default();
    start_with(&state, seams("deaf", &seen, 0, false, true), &hold(&[]));
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    assert!(stop_with(&state, Duration::from_millis(100)).is_err());
}
