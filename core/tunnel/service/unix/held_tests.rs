//! Tests for the hold tunnel loop (`held.rs`): the network, the tunnel and the DNS are stubs; the SOCKS server is real.

use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;
use crate::tunnel::service::real::unix_files::write_file;
use crate::tunnel::state::ServiceDns;

const SHORT: Duration = Duration::from_millis(10);

/// The name of a tunnel device of the system (not ours), as `Net::is_tunnel` knows it.
#[cfg(target_os = "macos")]
const SYSTEM_TUN: &str = "utun9";
#[cfg(target_os = "linux")]
const SYSTEM_TUN: &str = "tun9";

/// What the stubs saw.
#[derive(Default)]
struct Seen {
    net_asks: AtomicUsize,
    ifaces: Mutex<Vec<String>>,
    tuns: Mutex<Vec<String>>,
    restores: AtomicUsize,
    runs: Mutex<Vec<(SocketAddr, AppList)>>,
}

fn net_of(iface: &str) -> Net {
    Net {
        iface: iface.to_string(),
        router: "192.168.1.1".parse().unwrap(),
    }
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
    let base = dir(name);
    Arc::new(Seams {
        net: Box::new(move || {
            let asks = net.net_asks.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move {
                if asks >= no_net {
                    Look::Net(net_of("lo0"))
                } else {
                    Look::Down
                }
            })
        }),
        poll: Duration::from_secs(3600),
        tunnel: Box::new(move |addr, apps, stop, iface, tun| {
            run.ifaces.lock().unwrap().push(iface);
            run.tuns.lock().unwrap().push(tun);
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
        now: Box::new(|_| DnsBackup::None),
        restore: Box::new(move |_| {
            saved.restores.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        pause: SHORT,
        stop_wait: Duration::from_secs(5),
        dns_file: base.join("dns"),
        tun_file: base.join("hold-tun"),
        started: Box::leak(Box::new(AtomicBool::new(false))),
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
    let state = HeldState::default();
    start_with(&state, seams, &hold(&["a.exe"]), "utun10");
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    let (addr, list) = seen.runs.lock().unwrap()[0].clone();
    assert_eq!(addr.ip(), std::net::Ipv4Addr::LOCALHOST);
    assert_eq!(list, AppList::parse("a.exe"));
    assert!(TcpStream::connect(addr).is_ok());
    assert!(file.exists());
    stop_with(&state, Duration::from_secs(5)).unwrap();
    assert!(!file.exists());
    assert_eq!(seen.restores.load(Ordering::SeqCst), 1);
    assert!(TcpStream::connect(addr).is_err());
}

#[test]
fn waits_for_route() {
    let seen = Arc::new(Seen::default());
    let state = HeldState::default();
    start_with(
        &state,
        seams("route", &seen, 2, false, false),
        &hold(&[]),
        "utun10",
    );
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    assert_eq!(seen.net_asks.load(Ordering::SeqCst), 3);
    stop_with(&state, Duration::from_secs(5)).unwrap();
    assert_eq!(run_count(&seen), 1);
}

#[test]
fn dead_thread_restarts_on_same_apps() {
    let seen = Arc::new(Seen::default());
    let mut stubs = seams("dead", &seen, 0, false, false);
    let run = seen.clone();
    Arc::get_mut(&mut stubs).unwrap().tunnel = Box::new(move |addr, apps, stop, _, _| {
        let first = {
            let mut runs = run.runs.lock().unwrap();
            runs.push((addr, apps));
            runs.len() == 1
        };
        assert!(!first, "the first run panics");
        Box::pin(async move {
            stop.cancelled().await;
            Ok(())
        })
    });
    let state = HeldState::default();
    start_with(&state, stubs.clone(), &hold(&["a.exe"]), "utun10");
    wait_for("the thread died", || {
        state.lock().unwrap().as_ref().is_some_and(|r| !r.alive())
    });
    start_with(&state, stubs, &hold(&["a.exe"]), "utun10");
    wait_for("the second run", || run_count(&seen) == 2);
    stop_with(&state, Duration::from_secs(5)).unwrap();
}

#[test]
fn restarts_after_tunnel_error() {
    let seen = Arc::new(Seen::default());
    let state = HeldState::default();
    start_with(
        &state,
        seams("error", &seen, 0, true, false),
        &hold(&[]),
        "utun10",
    );
    wait_for("the second run", || run_count(&seen) == 2);
    assert_eq!(seen.restores.load(Ordering::SeqCst), 1);
    stop_with(&state, Duration::from_secs(5)).unwrap();
    assert_eq!(seen.restores.load(Ordering::SeqCst), 2);
}

#[test]
fn same_apps_once_new_apps_restart() {
    let seen = Arc::new(Seen::default());
    let seams = seams("apps", &seen, 0, false, false);
    let state = HeldState::default();
    start_with(&state, seams.clone(), &hold(&["a.exe"]), "utun10");
    wait_for("the first run", || run_count(&seen) == 1);
    start_with(&state, seams.clone(), &hold(&["a.exe"]), "utun10");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(run_count(&seen), 1);
    start_with(&state, seams, &hold(&["b.exe"]), "utun10");
    wait_for("the second run", || run_count(&seen) == 2);
    assert_eq!(seen.runs.lock().unwrap()[1].1, AppList::parse("b.exe"));
    stop_with(&state, Duration::from_secs(5)).unwrap();
    assert!(TcpStream::connect(seen.runs.lock().unwrap()[0].0).is_err());
}

#[test]
fn stop_when_idle_is_ok() {
    assert!(stop_with(&HeldState::default(), SHORT).is_ok());
}

/// The stubs with their own pause and wait of `stop`.
fn seams_timed(
    name: &str,
    seen: &Arc<Seen>,
    flags: (usize, bool, bool),
    pause: Duration,
    stop_wait: Duration,
) -> Arc<Seams> {
    let mut seams = seams(name, seen, flags.0, flags.1, flags.2);
    let own = Arc::get_mut(&mut seams).unwrap();
    own.pause = pause;
    own.stop_wait = stop_wait;
    seams
}

#[test]
fn stop_times_out() {
    // given: a tunnel that ignores the cancel
    let seen = Arc::new(Seen::default());
    let wait = Duration::from_millis(100);
    let seams = seams_timed("deaf", &seen, (0, false, true), SHORT, wait);
    let state = HeldState::default();
    start_with(&state, seams.clone(), &hold(&["a"]), "utun10");
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    // when/then: stop gives up
    assert!(stop_with(&state, wait).is_err());
    // and another list does not start a second tunnel over the live one
    start_with(&state, seams, &hold(&["b"]), "utun10");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(run_count(&seen), 1);
    // and the record is kept: stop fails again
    assert!(stop_with(&state, wait).is_err());
}

#[test]
fn start_after_a_slow_stop_replaces_the_cancelled_tunnel() {
    // given: a tunnel that ignores the cancel until it is let go
    let seen = Arc::new(Seen::default());
    let wait = Duration::from_millis(100);
    let mut seams = seams_timed(
        "slow",
        &seen,
        (0, false, false),
        SHORT,
        Duration::from_secs(5),
    );
    let gate = Arc::new(AtomicBool::new(false));
    let (run, open) = (seen.clone(), gate.clone());
    Arc::get_mut(&mut seams).unwrap().tunnel = Box::new(move |addr, apps, _, _, _| {
        run.runs.lock().unwrap().push((addr, apps));
        let open = open.clone();
        Box::pin(async move {
            while !open.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            Ok(())
        })
    });
    let state = HeldState::default();
    start_with(&state, seams.clone(), &hold(&["a"]), "utun10");
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    // when: stop gives up, then the tunnel is let go from another thread
    assert!(stop_with(&state, wait).is_err());
    let releaser = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        gate.store(true, Ordering::SeqCst);
    });
    start_with(&state, seams, &hold(&["a"]), "utun10");
    releaser.join().unwrap();
    // then: the same list started a second tunnel
    wait_for("a second run", || run_count(&seen) >= 2);
    assert!(stop_with(&state, Duration::from_secs(5)).is_ok());
}

#[test]
fn pauses_between_attempts() {
    // given: no network at all, a pause of 200 ms
    let seen = Arc::new(Seen::default());
    let ms = Duration::from_millis;
    let state = HeldState::default();
    let seams = seams_timed(
        "nonet",
        &seen,
        (usize::MAX, false, false),
        ms(200),
        ms(5000),
    );
    start_with(&state, seams, &hold(&[]), "utun10");
    std::thread::sleep(ms(500));
    // then: the network is asked a few times, not in a spin
    assert!(seen.net_asks.load(Ordering::SeqCst) <= 5);
    stop_with(&state, ms(5000)).unwrap();
    // given: a first run that fails, a pause of 500 ms
    let seen = Arc::new(Seen::default());
    let state = HeldState::default();
    let seams = seams_timed("again", &seen, (0, true, false), ms(500), ms(5000));
    start_with(&state, seams, &hold(&[]), "utun10");
    wait_for("the first run", || run_count(&seen) == 1);
    std::thread::sleep(ms(100));
    // then: the second run waits for the pause
    assert_eq!(run_count(&seen), 1);
    wait_for("the second run", || run_count(&seen) == 2);
    stop_with(&state, ms(5000)).unwrap();
}

/// The stubs with the answers of the network in turn (the last one repeats) and a short poll.
fn scripted(name: &str, seen: &Arc<Seen>, script: Vec<Look>) -> Arc<Seams> {
    let mut seams = seams(name, seen, 0, false, false);
    let own = Arc::get_mut(&mut seams).unwrap();
    let asks = seen.clone();
    own.poll = SHORT;
    own.net = Box::new(move || {
        let at = asks.net_asks.fetch_add(1, Ordering::SeqCst);
        let answer = script[at.min(script.len() - 1)].clone();
        Box::pin(async move { answer })
    });
    seams
}

#[test]
fn restarts_on_network_change() {
    let seen = Arc::new(Seen::default());
    let (a, b) = (Look::Net(net_of("en0")), Look::Net(net_of("en1")));
    let state = HeldState::default();
    start_with(
        &state,
        scripted("change", &seen, vec![a.clone(), a, b]),
        &hold(&["a"]),
        "utun10",
    );
    wait_for("the second run", || run_count(&seen) == 2);
    assert_eq!(*seen.ifaces.lock().unwrap(), ["en0", "en1"]);
    assert_eq!(seen.restores.load(Ordering::SeqCst), 1);
    stop_with(&state, Duration::from_secs(5)).unwrap();
}

#[test]
fn same_network_keeps_tunnel() {
    let seen = Arc::new(Seen::default());
    let state = HeldState::default();
    start_with(
        &state,
        scripted("same", &seen, vec![Look::Net(net_of("en0"))]),
        &hold(&["a"]),
        "utun10",
    );
    wait_for("five polls", || seen.net_asks.load(Ordering::SeqCst) >= 6);
    assert_eq!(run_count(&seen), 1);
    assert!(TcpStream::connect(seen.runs.lock().unwrap()[0].0).is_ok());
    stop_with(&state, Duration::from_secs(5)).unwrap();
}

#[test]
fn network_lost_then_back() {
    let seen = Arc::new(Seen::default());
    let a = Look::Net(net_of("en0"));
    let script = vec![a.clone(), a.clone(), Look::Down, Look::Down, a];
    let state = HeldState::default();
    start_with(
        &state,
        scripted("lost", &seen, script),
        &hold(&["a"]),
        "utun10",
    );
    wait_for("the second run", || run_count(&seen) == 2);
    assert_eq!(*seen.ifaces.lock().unwrap(), ["en0", "en0"]);
    stop_with(&state, Duration::from_secs(5)).unwrap();
}

#[test]
fn a_silent_net_keeps_the_running_tunnel() {
    let seen = Arc::new(Seen::default());
    let a = Look::Net(net_of("en0"));
    let script = vec![a.clone(), Look::Silent, Look::Silent, a];
    let state = HeldState::default();
    start_with(
        &state,
        scripted("silent-keeps", &seen, script),
        &hold(&["a"]),
        "utun10",
    );
    wait_for("four polls", || seen.net_asks.load(Ordering::SeqCst) >= 6);
    assert_eq!(run_count(&seen), 1);
    assert_eq!(seen.restores.load(Ordering::SeqCst), 0);
    assert!(TcpStream::connect(seen.runs.lock().unwrap()[0].0).is_ok());
    stop_with(&state, Duration::from_secs(5)).unwrap();
}

#[test]
fn a_silent_net_then_a_changed_net_rebuilds() {
    let seen = Arc::new(Seen::default());
    let (a, b) = (Look::Net(net_of("en0")), Look::Net(net_of("en1")));
    let script = vec![a.clone(), a, Look::Silent, b];
    let state = HeldState::default();
    start_with(
        &state,
        scripted("silent-change", &seen, script),
        &hold(&["a"]),
        "utun10",
    );
    wait_for("the second run", || run_count(&seen) == 2);
    assert_eq!(*seen.ifaces.lock().unwrap(), ["en0", "en1"]);
    stop_with(&state, Duration::from_secs(5)).unwrap();
}

#[test]
fn a_silent_net_before_start_waits_like_no_net() {
    let seen = Arc::new(Seen::default());
    let script = vec![Look::Silent, Look::Silent, Look::Net(net_of("en0"))];
    let state = HeldState::default();
    start_with(
        &state,
        scripted("silent-first", &seen, script),
        &hold(&["a"]),
        "utun10",
    );
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    assert_eq!(*seen.ifaces.lock().unwrap(), ["en0"]);
    assert!(seen.net_asks.load(Ordering::SeqCst) >= 3);
    stop_with(&state, Duration::from_secs(5)).unwrap();
}

#[test]
fn utun_primary_is_not_a_change() {
    let seen = Arc::new(Seen::default());
    let script = vec![Look::Net(net_of("en0")), Look::Net(net_of(SYSTEM_TUN))];
    let state = HeldState::default();
    start_with(
        &state,
        scripted("utun", &seen, script),
        &hold(&["a"]),
        "utun10",
    );
    wait_for("six polls", || seen.net_asks.load(Ordering::SeqCst) >= 7);
    assert_eq!(run_count(&seen), 1);
    assert!(TcpStream::connect(seen.runs.lock().unwrap()[0].0).is_ok());
    stop_with(&state, Duration::from_secs(5)).unwrap();
}

#[test]
fn utun_primary_before_start_waits() {
    let seen = Arc::new(Seen::default());
    let utun = Net {
        iface: SYSTEM_TUN.to_string(),
        router: "198.18.0.1".parse().unwrap(),
    };
    let script = vec![
        Look::Net(utun.clone()),
        Look::Net(utun),
        Look::Net(net_of("en0")),
    ];
    let state = HeldState::default();
    start_with(
        &state,
        scripted("utun-first", &seen, script),
        &hold(&["a"]),
        "utun10",
    );
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    assert_eq!(*seen.ifaces.lock().unwrap(), ["en0"]);
    assert!(seen.net_asks.load(Ordering::SeqCst) >= 3);
    stop_with(&state, Duration::from_secs(5)).unwrap();
}

#[test]
fn network_change_waits_for_the_old_tunnel() {
    let seen = Arc::new(Seen::default());
    let mut a = net_of("en0");
    let mut b = net_of("en0");
    a.router = "192.168.1.1".parse().unwrap();
    b.router = "10.0.0.1".parse().unwrap();
    let mut stubs = scripted(
        "wait",
        &seen,
        vec![Look::Net(a.clone()), Look::Net(a), Look::Net(b)],
    );
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let (runs, entries) = (seen.clone(), log.clone());
    Arc::get_mut(&mut stubs).unwrap().tunnel = Box::new(move |addr, apps, stop, iface, _| {
        entries.lock().unwrap().push(format!("up {iface}"));
        runs.runs.lock().unwrap().push((addr, apps));
        let entries = entries.clone();
        Box::pin(async move {
            stop.cancelled().await;
            tokio::time::sleep(Duration::from_millis(50)).await;
            entries.lock().unwrap().push(format!("down {iface}"));
            Ok(())
        })
    });
    let state = HeldState::default();
    start_with(&state, stubs, &hold(&["a"]), "utun10");
    wait_for("the second run", || run_count(&seen) == 2);
    assert_eq!(*log.lock().unwrap(), ["up en0", "down en0", "up en0"]);
    assert_eq!(seen.restores.load(Ordering::SeqCst), 1);
    stop_with(&state, Duration::from_secs(5)).unwrap();
}

#[test]
fn held_adopts_stale_dns_file() {
    let seen = Arc::new(Seen::default());
    let mut seams = seams("adopt", &seen, 0, false, false);
    let stale = DnsBackup::Services(vec![ServiceDns {
        service: "Wi-Fi".to_string(),
        servers: vec!["1.1.1.1".to_string()],
    }]);
    write_file(&seams.dns_file, &stale).unwrap();
    let own = Arc::get_mut(&mut seams).unwrap();
    let system = stale.clone();
    own.backup = Box::new(move || system.clone());
    own.now = Box::new(|saved| saved.clone());
    let put = Arc::new(Mutex::new(Vec::new()));
    let seen_put = put.clone();
    own.restore = Box::new(move |got| {
        seen_put.lock().unwrap().push(got.clone());
        Ok(())
    });
    let (file, started) = (seams.dns_file.clone(), seams.started);
    let state = HeldState::default();
    start_with(&state, seams, &hold(&["a.exe"]), "utun10");
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    assert!(started.load(Ordering::SeqCst));
    assert!(file.exists());
    stop_with(&state, Duration::from_secs(5)).unwrap();
    assert_eq!(*put.lock().unwrap(), vec![stale]);
    assert!(!file.exists());
}

#[test]
fn held_tunnel_gets_the_name() {
    let seen = Arc::new(Seen::default());
    let state = HeldState::default();
    start_with(
        &state,
        seams("name", &seen, 0, false, false),
        &hold(&["a"]),
        "utun12",
    );
    wait_for("the run", || run_count(&seen) == 1);
    assert_eq!(*seen.tuns.lock().unwrap(), ["utun12"]);
    stop_with(&state, Duration::from_secs(5)).unwrap();
}

#[test]
fn hold_runtime_allows_block_in_place() {
    let runtime = hold_runtime().unwrap();
    runtime.block_on(async { tokio::task::block_in_place(|| {}) });
}

#[test]
fn held_end_puts_dns_back() {
    let seen = Arc::new(Seen::default());
    let seams = seams("end-put", &seen, 0, false, false);
    let file = seams.dns_file.clone();
    let state = HeldState::default();
    start_with(&state, seams, &hold(&["a.exe"]), "utun10");
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    stop_with(&state, Duration::from_secs(5)).unwrap();
    assert_eq!(seen.restores.load(Ordering::SeqCst), 1);
    assert!(!file.exists());
}

#[test]
fn held_marks_its_device_while_it_runs() {
    let seen = Arc::new(Seen::default());
    let seams = seams("mark", &seen, 0, false, false);
    let file = seams.tun_file.clone();
    let state = HeldState::default();
    start_with(&state, seams, &hold(&["a.exe"]), "utun12");
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "utun12");
    stop_with(&state, Duration::from_secs(5)).unwrap();
    assert!(!file.exists());
}

#[test]
fn failed_tunnel_clears_the_mark() {
    let seen = Arc::new(Seen::default());
    let mut seams = seams("mark-fail", &seen, 0, false, false);
    let own = Arc::get_mut(&mut seams).unwrap();
    own.tunnel = Box::new(|_, _, _, _, _| Box::pin(async { Err(anyhow!("tun2proxy failed")) }));
    own.pause = Duration::from_secs(3600);
    let file = seams.tun_file.clone();
    std::fs::write(&file, "utun9").unwrap();
    let state = HeldState::default();
    start_with(&state, seams, &hold(&["a.exe"]), "utun12");
    wait_for("the mark is cleared", || !file.exists());
    stop_with(&state, Duration::from_secs(5)).unwrap();
}

#[test]
fn blocking_runs_directly_on_current_thread() {
    assert_eq!(blocking(|| 7), 7);
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    assert_eq!(rt.block_on(async { blocking(|| 7) }), 7);
}

#[test]
fn blocking_frees_the_worker_on_multi_thread() {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let seen = rt.block_on(async {
        let (tx, rx) = tokio::sync::oneshot::channel();
        crate::node::output::spawn(async move {
            let flag = Arc::new(AtomicBool::new(false));
            let set = flag.clone();
            crate::node::output::spawn(async move { set.store(true, SeqCst) });
            let seen = blocking(|| {
                std::thread::sleep(std::time::Duration::from_millis(300));
                flag.load(SeqCst)
            });
            let _ = tx.send(seen);
        });
        rx.await.unwrap()
    });
    assert!(seen);
}

#[test]
fn dns_file_goes_when_now_is_settled() {
    // given: a copy on record, and a system that shows other servers than the copy
    let seen = Arc::new(Seen::default());
    let mut seams = seams("settled", &seen, 0, false, false);
    let copy = DnsBackup::ResolvConf("nameserver 192.0.2.1\n".to_string());
    write_file(&seams.dns_file, &copy).unwrap();
    let own = Arc::get_mut(&mut seams).unwrap();
    own.backup = Box::new(|| DnsBackup::ResolvConf("nameserver 192.0.2.9\n".to_string()));
    own.now = Box::new(|saved| saved.clone());
    let file = seams.dns_file.clone();
    let state = HeldState::default();
    start_with(&state, seams, &hold(&["a.exe"]), "utun10");
    wait_for("the tunnel runs", || run_count(&seen) == 1);
    // when: the loop stops and `now` calls the system settled
    stop_with(&state, Duration::from_secs(5)).unwrap();
    // then: the file is gone
    assert!(!file.exists());
}
