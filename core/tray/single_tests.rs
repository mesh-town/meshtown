//! Tests of the single-tray lock and the show request file.

use std::path::PathBuf;
use std::sync::Mutex;

use super::*;

fn scratch(name: &str) -> PathBuf {
    static NEXT: portable_atomic::AtomicU64 = portable_atomic::AtomicU64::new(0);
    let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mesh-single-{name}-{}-{seq}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn first(dir: &Path) -> Option<FileLock> {
    match enter(dir, false) {
        Entry::Run(lock) => lock,
        Entry::Exit => panic!("the first tray must run"),
    }
}

#[test]
fn second_tray_exits_zero() {
    let dir = scratch("second");
    let _held = first(&dir);
    assert!(matches!(enter(&dir, false), Entry::Exit));
    assert!(!dir.join(SHOW_NAME).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn second_tray_open_writes_show_flag() {
    let dir = scratch("open");
    let _held = first(&dir);
    assert!(matches!(enter(&dir, true), Entry::Exit));
    assert!(dir.join(SHOW_NAME).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stale_show_flag_removed_at_start() {
    let dir = scratch("stale");
    std::fs::write(dir.join(SHOW_NAME), b"").unwrap();
    let _held = first(&dir);
    assert!(!dir.join(SHOW_NAME).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn show_flag_becomes_menu_open() {
    let dir = scratch("show");
    let seen: Mutex<Vec<String>> = Mutex::default();
    let send = |cmd: TrayCmd| {
        if let TrayCmd::Menu(id) = cmd {
            seen.lock().unwrap().push(id);
        }
    };
    poll_show(&dir, &send);
    assert!(seen.lock().unwrap().is_empty());
    std::fs::write(dir.join(SHOW_NAME), b"").unwrap();
    poll_show(&dir, &send);
    poll_show(&dir, &send);
    assert_eq!(*seen.lock().unwrap(), [super::super::MENU_OPEN.to_string()]);
    assert!(!dir.join(SHOW_NAME).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_dir_is_created_and_locked() {
    let dir = scratch("missing").join("a").join("b");
    assert!(!dir.exists());
    let entry = enter(&dir, false);
    assert!(dir.is_dir());
    assert!(matches!(entry, Entry::Run(Some(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn second_enter_on_new_dir_exits() {
    let dir = scratch("newdir").join("fresh");
    let _held = first(&dir);
    assert!(matches!(enter(&dir, true), Entry::Exit));
    assert!(dir.join(SHOW_NAME).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn missing_dir_is_created_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("private").join("fresh");
    let _held = first(&dir);
    let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700);
    let _ = std::fs::remove_dir_all(&dir);
}
