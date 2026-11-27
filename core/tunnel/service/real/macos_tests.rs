use std::cell::Cell;
use std::path::PathBuf;

use super::{restore_stale_in, store, write_file, DNS_FILE, HOLD_FILE};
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
    restore_stale_in(&dir, put);
    assert_eq!(calls.get(), 1);
    assert!(!dir.join(DNS_FILE).exists());
    restore_stale_in(&dir, |_| panic!("nothing is left to put back"));
    let _ = std::fs::remove_dir_all(&dir);
}
