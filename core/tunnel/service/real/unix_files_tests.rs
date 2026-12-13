use std::cell::Cell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{erase_mark, remember_in, restore_in, store, write_file, Memo, DNS_FILE};
use crate::tunnel::dns::TUN_GATEWAY;
use crate::tunnel::service::hold::Hold;
use crate::tunnel::state::{DnsBackup, ServiceDns};

pub(in crate::tunnel::service::real) fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mt-macos-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub(in crate::tunnel::service::real) fn hold() -> Hold {
    Hold {
        apps: vec!["Safari.app".to_string()],
        paths: vec!["/Applications/Safari.app/Contents/MacOS/Safari".to_string()],
    }
}

pub(in crate::tunnel::service::real) fn memo() -> Memo {
    Memo {
        dns: DnsBackup::Services(Vec::new()),
    }
}

/// Runs `restore_in` on `dir`; the DNS and wall calls are counted.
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

pub(in crate::tunnel::service::real) fn read_back(path: &std::path::Path) -> Option<DnsBackup> {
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

fn tunnel_dns() -> DnsBackup {
    DnsBackup::Services(vec![ServiceDns {
        service: "Wi-Fi".to_string(),
        servers: vec![TUN_GATEWAY.to_string()],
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

fn plain_dns() -> DnsBackup {
    DnsBackup::Services(vec![ServiceDns {
        service: "Wi-Fi".to_string(),
        servers: vec!["1.1.1.1".to_string()],
    }])
}

fn clean_dns() -> DnsBackup {
    DnsBackup::Services(vec![ServiceDns {
        service: "Wi-Fi".to_string(),
        servers: Vec::new(),
    }])
}

#[test]
fn remember_without_stale_file_backs_up_system() {
    let dir = dir("backup");
    let got = remember_in(&dir, plain_dns, &AtomicBool::new(false));
    assert_eq!(got.dns, plain_dns());
    assert_eq!(read_back(&dir.join(DNS_FILE)), Some(plain_dns()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn backup_with_tunnel_address_is_not_the_prior_dns() {
    let dir = dir("backup-tunnel");
    let got = remember_in(&dir, tunnel_dns, &AtomicBool::new(false));
    assert_eq!(got.dns, clean_dns());
    assert_eq!(read_back(&dir.join(DNS_FILE)), Some(clean_dns()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn adopted_file_with_tunnel_address_is_cleaned_in_memo_only() {
    let dir = dir("adopt-tunnel");
    let path = dir.join(DNS_FILE);
    write_file(&path, &tunnel_dns()).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let got = remember_in(&dir, || panic!("a file is there"), &AtomicBool::new(false));
    assert_eq!(got.dns, clean_dns());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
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
    let memo = Memo { dns: plain_dns() };
    write_file(&path, &memo.dns).unwrap();
    restore_in(
        &dir,
        memo,
        true,
        (|_: &DnsBackup| Ok(()), tunnel_dns),
        |_| Ok(()),
    );
    assert!(path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn readback_with_extra_service_removes_file() {
    let dir = dir("readback-extra");
    let path = dir.join(DNS_FILE);
    write_file(&path, &plain_dns()).unwrap();
    let DnsBackup::Services(mut now) = plain_dns() else {
        unreachable!()
    };
    now.push(ServiceDns {
        service: "VPN".to_string(),
        servers: vec![TUN_GATEWAY.to_string()],
    });
    let read = || DnsBackup::Services(now);
    super::put_back(&path, &plain_dns(), |_| Ok(()), read);
    assert!(!path.exists());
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
