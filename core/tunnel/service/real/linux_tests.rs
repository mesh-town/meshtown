use std::cell::{Cell, RefCell};
use std::sync::atomic::AtomicBool;

use super::{restore_at, stale_in};
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::real::unix_files::tests::{dir, hold};
use crate::tunnel::service::real::unix_files::{store, write_file, Memo, DNS_FILE};
use crate::tunnel::state::DnsBackup;

fn resolv(text: &str) -> DnsBackup {
    DnsBackup::ResolvConf(text.to_string())
}

fn saved() -> DnsBackup {
    resolv("nameserver 192.168.1.1\n")
}

fn on_tunnel() -> DnsBackup {
    resolv("nameserver 10.0.0.1\n")
}

#[test]
fn stale_dns_restored_once_and_file_removed() {
    let dir = dir("linux-stale");
    write_file(&dir.join(DNS_FILE), &saved()).unwrap();
    let calls = Cell::new(0);
    let put = |got: &DnsBackup| {
        assert_eq!(got, &saved());
        calls.set(calls.get() + 1);
        Ok(())
    };
    stale_in(&dir, put, saved, &AtomicBool::new(false));
    assert_eq!(calls.get(), 1);
    assert!(!dir.join(DNS_FILE).exists());
    stale_in(
        &dir,
        |_| panic!("nothing is left to put back"),
        saved,
        &AtomicBool::new(false),
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stale_dns_left_alone_when_a_tunnel_started() {
    let dir = dir("linux-started");
    write_file(&dir.join(DNS_FILE), &saved()).unwrap();
    stale_in(
        &dir,
        |_| panic!("a tunnel owns the DNS"),
        saved,
        &AtomicBool::new(true),
    );
    assert!(dir.join(DNS_FILE).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_kept_when_still_on_tunnel() {
    let dir = dir("linux-kept");
    write_file(&dir.join(DNS_FILE), &saved()).unwrap();
    stale_in(&dir, |_| Ok(()), on_tunnel, &AtomicBool::new(false));
    assert!(dir.join(DNS_FILE).exists(), "the put did not take hold");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_goes_when_the_system_owns_resolv_conf() {
    let dir = dir("linux-owned");
    write_file(&dir.join(DNS_FILE), &saved()).unwrap();
    let other = || resolv("nameserver 9.9.9.9\n");
    stale_in(&dir, |_| Ok(()), other, &AtomicBool::new(false));
    assert!(!dir.join(DNS_FILE).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn restore_recloses_all_when_stopping() {
    let dir = dir("linux-reclose");
    store::write_in(&dir, Some(&hold())).unwrap();
    let closed: RefCell<Vec<Hold>> = RefCell::new(Vec::new());
    let close = |h: &Hold| {
        closed.borrow_mut().push(h.clone());
        Ok(())
    };
    let memo = || Memo { dns: saved() };
    restore_at(&dir, memo(), false, (|_: &DnsBackup| Ok(()), saved), close);
    assert_eq!(closed.borrow().len(), 1);
    assert!(
        closed.borrow()[0].apps.is_empty(),
        "stopping: the wall shuts for all programs"
    );
    let close = |h: &Hold| {
        closed.borrow_mut().push(h.clone());
        Ok(())
    };
    restore_at(&dir, memo(), true, (|_: &DnsBackup| Ok(()), saved), close);
    assert_eq!(closed.borrow()[1], hold(), "a failed start: the hold stays");
    let _ = std::fs::remove_dir_all(&dir);
}
