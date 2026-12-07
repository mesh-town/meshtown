use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::Mutex;

use super::{restore_stale_in, start_in, Retry};
use crate::tunnel::service::real::unix_files::tests::{dir, memo, read_back};
use crate::tunnel::service::real::unix_files::{adopt_or_backup, write_file, DNS_FILE};
use crate::tunnel::state::{DnsBackup, ServiceDns};

#[test]
fn stale_dns_restored_once() {
    let dir = dir("dns");
    let saved = DnsBackup::Services(vec![ServiceDns {
        service: "Wi-Fi".to_string(),
        servers: vec!["1.1.1.1".to_string()],
    }]);
    write_file(&dir.join(DNS_FILE), &saved).unwrap();
    let calls = Cell::new(0);
    let put = |got: &DnsBackup| {
        assert_eq!(got, &saved);
        calls.set(calls.get() + 1);
        Ok(())
    };
    restore_stale_in(&dir, put, quick(3), &AtomicBool::new(false));
    assert_eq!(calls.get(), 1);
    assert!(!dir.join(DNS_FILE).exists());
    restore_stale_in(
        &dir,
        |_| panic!("nothing is left to put back"),
        quick(3),
        &AtomicBool::new(false),
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stale_dns_unreadable_or_failed_is_removed() {
    let dir = dir("stale-bad");
    let path = dir.join(DNS_FILE);
    std::fs::write(&path, "not a backup").unwrap();
    restore_stale_in(
        &dir,
        |_| panic!("an unreadable file is not put back"),
        quick(3),
        &AtomicBool::new(false),
    );
    assert!(!path.exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stale_dns_kept_until_put_succeeds() {
    let dir = dir("stale-retry");
    let path = dir.join(DNS_FILE);
    write_file(&path, &memo().dns).unwrap();
    let calls = Cell::new(0);
    let put = |_: &DnsBackup| {
        calls.set(calls.get() + 1);
        if calls.get() == 1 {
            assert!(path.exists(), "the file stays after a failure");
            return Err(std::io::Error::other("refused"));
        }
        Ok(())
    };
    restore_stale_in(&dir, put, quick(5), &AtomicBool::new(false));
    assert_eq!(calls.get(), 2);
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stale_dns_gives_up_after_limit() {
    let dir = dir("stale-limit");
    let path = dir.join(DNS_FILE);
    write_file(&path, &memo().dns).unwrap();
    let calls = Cell::new(0);
    let put = |_: &DnsBackup| {
        calls.set(calls.get() + 1);
        Err(std::io::Error::other("refused"))
    };
    restore_stale_in(&dir, put, quick(3), &AtomicBool::new(false));
    assert_eq!(calls.get(), 3);
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fresh_dns_file_not_removed_by_retry() {
    let dir = dir("stale-fresh");
    let path = dir.join(DNS_FILE);
    write_file(&path, &memo().dns).unwrap();
    let fresh = DnsBackup::Services(vec![ServiceDns {
        service: "Wi-Fi".to_string(),
        servers: vec!["9.9.9.9".to_string()],
    }]);
    let calls = Cell::new(0);
    let put = |_: &DnsBackup| {
        calls.set(calls.get() + 1);
        write_file(&path, &fresh).unwrap();
        Err(std::io::Error::other("refused"))
    };
    restore_stale_in(&dir, put, quick(5), &AtomicBool::new(false));
    assert_eq!(calls.get(), 1);
    assert_eq!(read_back(&path), Some(fresh));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn retry_yields_to_tunnel() {
    let dir = dir("yield");
    let path = dir.join(DNS_FILE);
    write_file(&path, &memo().dns).unwrap();
    let started = AtomicBool::new(false);
    let calls = Cell::new(0);
    let put = |_: &DnsBackup| {
        calls.set(calls.get() + 1);
        started.store(true, Ordering::SeqCst);
        Err(std::io::Error::other("refused"))
    };
    restore_stale_in(&dir, put, quick(5), &started);
    assert_eq!(calls.get(), 1);
    assert_eq!(read_back(&path), Some(memo().dns));
    let _ = std::fs::remove_dir_all(&dir);
}

fn quick(tries: u32) -> Retry {
    Retry {
        tries,
        pause: std::time::Duration::ZERO,
    }
}

#[test]
fn fresh_dns_file_kept_after_put_succeeds() {
    let dir = dir("stale-fresh-ok");
    let path = dir.join(DNS_FILE);
    write_file(&path, &memo().dns).unwrap();
    let fresh = DnsBackup::Services(vec![ServiceDns {
        service: "Wi-Fi".to_string(),
        servers: vec!["9.9.9.9".to_string()],
    }]);
    let calls = Cell::new(0);
    let put = |_: &DnsBackup| {
        calls.set(calls.get() + 1);
        write_file(&path, &fresh).unwrap();
        Ok(())
    };
    restore_stale_in(&dir, put, quick(3), &AtomicBool::new(false));
    assert_eq!(calls.get(), 1);
    assert_eq!(read_back(&path), Some(fresh));
    let _ = std::fs::remove_dir_all(&dir);
}

fn one_service(servers: &[&str]) -> DnsBackup {
    DnsBackup::Services(vec![ServiceDns {
        service: "Wi-Fi".to_string(),
        servers: servers.iter().map(|s| s.to_string()).collect(),
    }])
}

#[test]
fn stale_put_gets_the_copy_without_the_tunnel_address() {
    let dir = dir("stale-clean");
    let path = dir.join(DNS_FILE);
    write_file(&path, &one_service(&["10.0.0.1", "1.1.1.1"])).unwrap();
    let calls = Cell::new(0);
    let put = |got: &DnsBackup| {
        assert_eq!(got, &one_service(&["1.1.1.1"]));
        calls.set(calls.get() + 1);
        Ok(())
    };
    restore_stale_in(&dir, put, quick(3), &AtomicBool::new(false));
    assert_eq!(calls.get(), 1);
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn start_waits_for_a_put_in_progress() {
    for run in 0..5 {
        waits_once(&format!("wait-{run}"));
    }
}

fn waits_once(name: &str) {
    let dir = dir(name);
    let path = dir.join(DNS_FILE);
    write_file(&path, &memo().dns).unwrap();
    let (in_put, in_put_rx) = channel();
    let (allow, allow_rx) = channel::<()>();
    let log = Mutex::new(Vec::new());
    let started = AtomicBool::new(false);
    let (log, started, dir) = (&log, &started, &dir);
    std::thread::scope(|scope| {
        scope.spawn(move || {
            let put = move |_: &DnsBackup| {
                in_put.send(()).unwrap();
                allow_rx.recv().unwrap();
                log.lock().unwrap().push("put");
                Ok(())
            };
            restore_stale_in(dir, put, quick(3), started);
        });
        in_put_rx.recv().unwrap();
        let adopt = scope.spawn(move || {
            adopt_or_backup(&dir.join("other"), || memo().dns, started);
            log.lock().unwrap().push("adopt");
        });
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(
            log.lock().unwrap().is_empty(),
            "the start waits for the put"
        );
        allow.send(()).unwrap();
        adopt.join().unwrap();
    });
    assert_eq!(*log.lock().unwrap(), ["put", "adopt"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn start_proceeds_while_the_stale_put_pauses() {
    for run in 0..5 {
        proceeds_once(&format!("pause-{run}"));
    }
}

fn proceeds_once(name: &str) {
    let dir = dir(name);
    let path = dir.join(DNS_FILE);
    write_file(&path, &memo().dns).unwrap();
    let (in_put, in_put_rx) = channel();
    let puts = AtomicUsize::new(0);
    let started = AtomicBool::new(false);
    let retry = Retry {
        tries: 2,
        pause: std::time::Duration::from_millis(300),
    };
    let (puts, started, dir) = (&puts, &started, &dir);
    std::thread::scope(|scope| {
        let stale = scope.spawn(move || {
            let put = move |_: &DnsBackup| {
                if puts.fetch_add(1, Ordering::SeqCst) == 0 {
                    in_put.send(()).unwrap();
                }
                Err(std::io::Error::other("refused"))
            };
            restore_stale_in(dir, put, retry, started);
        });
        in_put_rx.recv().unwrap();
        let adopt = scope.spawn(move || {
            adopt_or_backup(&dir.join("other"), || memo().dns, started);
        });
        adopt.join().unwrap();
        assert_eq!(puts.load(Ordering::SeqCst), 1);
        stale.join().unwrap();
    });
    assert_eq!(puts.load(Ordering::SeqCst), 1);
    assert!(path.exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn start_in_erases_the_hold_mark_and_runs_background() {
    let dir = dir("start-in");
    let mark = dir.join(crate::tunnel::service::proto::HOLD_TUN_FILE);
    std::fs::write(&mark, "utun9").unwrap();
    let calls = Cell::new(0);
    start_in(&dir, || calls.set(calls.get() + 1));
    assert!(!mark.exists());
    assert_eq!(calls.get(), 1);
    start_in(&dir, || calls.set(calls.get() + 1));
    assert_eq!(calls.get(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}
