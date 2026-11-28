use std::cell::Cell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{
    erase_mark, remember_in, restore_in, restore_stale_in, store, write_file, Memo, Retry,
    DNS_FILE, HOLD_FILE,
};
use crate::tunnel::service::hold::Hold;
use crate::tunnel::state::{DnsBackup, ServiceDns};

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mt-macos-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn hold() -> Hold {
    Hold {
        apps: vec!["Safari.app".to_string()],
        paths: vec!["/Applications/Safari.app/Contents/MacOS/Safari".to_string()],
    }
}

#[test]
fn hold_file_roundtrip() {
    let dir = dir("hold");
    assert_eq!(store::read_in(&dir), None);
    store::write_in(&dir, Some(&hold())).unwrap();
    assert_eq!(store::read_in(&dir), Some(hold()));
    store::write_in(&dir, Some(&Hold::default())).unwrap();
    assert_eq!(store::read_in(&dir), Some(Hold::default()));
    store::write_in(&dir, None).unwrap();
    assert_eq!(store::read_in(&dir), None);
    store::write_in(&dir, None).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unreadable_hold_is_erased() {
    let dir = dir("bad-hold");
    let path = dir.join(HOLD_FILE);
    std::fs::write(&path, "not a record").unwrap();
    assert_eq!(store::read_in(&dir), None);
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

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

fn memo() -> Memo {
    Memo {
        dns: DnsBackup::Services(Vec::new()),
    }
}

/// Runs `restore_in` on `dir`; the calls of the DNS and of the wall are counted.
fn run_restore(dir: &std::path::Path) -> (usize, Vec<Hold>) {
    let puts = Cell::new(0);
    let closed = std::cell::RefCell::new(Vec::new());
    let put = |_: &DnsBackup| {
        puts.set(puts.get() + 1);
        Ok(())
    };
    let close = |hold: &Hold| {
        closed.borrow_mut().push(hold.clone());
        Ok(())
    };
    restore_in(dir, memo(), true, (put, || memo().dns), close);
    (puts.get(), closed.into_inner())
}

#[test]
fn restore_after_tunnel() {
    let dir = dir("after");
    write_file(&dir.join(DNS_FILE), &memo().dns).unwrap();
    assert_eq!(
        run_restore(&dir),
        (1, Vec::new()),
        "a clean stop puts the copy back too"
    );
    assert!(!dir.join(DNS_FILE).exists());

    write_file(&dir.join(DNS_FILE), &memo().dns).unwrap();
    assert_eq!(run_restore(&dir), (1, Vec::new()));
    assert!(!dir.join(DNS_FILE).exists());

    store::write_in(&dir, Some(&hold())).unwrap();
    assert_eq!(run_restore(&dir), (1, vec![hold()]));
    assert_eq!(store::read_in(&dir), Some(hold()));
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

fn quick(tries: u32) -> Retry {
    Retry {
        tries,
        pause: std::time::Duration::ZERO,
    }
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

fn read_back(path: &std::path::Path) -> Option<DnsBackup> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

#[test]
fn restore_while_stopping_closes_the_wall_for_all_apps() {
    let dir = dir("stopping");
    let held = Hold {
        apps: vec!["curl".into()],
        paths: vec![],
    };
    store::write_in(&dir, Some(&held)).unwrap();
    write_file(&dir.join(DNS_FILE), &memo().dns).unwrap();
    let closed = std::cell::RefCell::new(Vec::new());
    restore_in(
        &dir,
        memo(),
        false,
        (|_: &DnsBackup| Ok(()), || memo().dns),
        |hold| {
            closed.borrow_mut().push(hold.clone());
            Ok(())
        },
    );
    let closed = closed.into_inner();
    assert_eq!(closed.len(), 1);
    assert!(closed[0].apps.is_empty());
    assert!(!dir.join(DNS_FILE).exists());
    assert_eq!(store::read_in(&dir).unwrap().apps, ["curl"]);
    assert_eq!(run_restore(&dir).1[0].apps, ["curl"]);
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

fn tunnel_dns() -> DnsBackup {
    DnsBackup::Services(vec![ServiceDns {
        service: "Wi-Fi".to_string(),
        servers: vec!["10.0.0.1".to_string()],
    }])
}

#[test]
fn remember_adopts_stale_file() {
    let dir = dir("adopt");
    let path = dir.join(DNS_FILE);
    let stale = memo().dns;
    write_file(&path, &stale).unwrap();
    let started = AtomicBool::new(false);
    let got = remember_in(&dir, || panic!("the system DNS is the tunnel's"), &started);
    assert_eq!(got.dns, stale);
    assert_eq!(read_back(&path), Some(stale));
    assert!(started.load(Ordering::SeqCst));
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

#[test]
fn remember_without_stale_file_backs_up_system() {
    let dir = dir("backup");
    let got = remember_in(&dir, tunnel_dns, &AtomicBool::new(false));
    assert_eq!(got.dns, tunnel_dns());
    assert_eq!(read_back(&dir.join(DNS_FILE)), Some(tunnel_dns()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn restore_puts_adopted_dns_after_clean_stop() {
    let dir = dir("adopt-stop");
    let path = dir.join(DNS_FILE);
    write_file(&path, &memo().dns).unwrap();
    let memo = remember_in(
        &dir,
        || panic!("the system DNS is the tunnel's"),
        &AtomicBool::new(false),
    );
    let put_with = std::cell::RefCell::new(Vec::new());
    let put = |got: &DnsBackup| {
        put_with.borrow_mut().push(got.clone());
        Ok(())
    };
    restore_in(&dir, memo, true, (put, || self::memo().dns), |_| Ok(()));
    assert_eq!(put_with.into_inner(), vec![self::memo().dns]);
    assert!(!path.exists());
}

#[test]
fn clean_stop_puts_dns_back() {
    let dir = dir("clean-put");
    let path = dir.join(DNS_FILE);
    write_file(&path, &memo().dns).unwrap();
    assert_eq!(run_restore(&dir), (1, Vec::new()));
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn failed_put_keeps_file() {
    let dir = dir("put-fails");
    let path = dir.join(DNS_FILE);
    write_file(&path, &memo().dns).unwrap();
    let put = |_: &DnsBackup| Err(std::io::Error::other("refused"));
    restore_in(&dir, memo(), true, (put, || memo().dns), |_| Ok(()));
    assert!(path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mismatched_readback_keeps_file() {
    let dir = dir("readback");
    let path = dir.join(DNS_FILE);
    write_file(&path, &memo().dns).unwrap();
    restore_in(
        &dir,
        memo(),
        true,
        (|_: &DnsBackup| Ok(()), tunnel_dns),
        |_| Ok(()),
    );
    assert!(path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mark_is_replaced_and_erased() {
    let dir = dir("mark");
    let path = dir.join("hold-tun");
    super::write_mark(&path, "utun9").unwrap();
    super::write_mark(&path, "utun11").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "utun11");
    erase_mark(&path);
    assert!(!path.exists());
    erase_mark(&path);
    let _ = std::fs::remove_dir_all(&dir);
}
