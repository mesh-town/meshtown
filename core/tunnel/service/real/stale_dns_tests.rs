use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{restore_stale_in, Retry};
use crate::tunnel::service::real::macos::tests::{dir, memo, read_back};
use crate::tunnel::service::real::macos::{write_file, DNS_FILE};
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
