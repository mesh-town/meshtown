use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::{open_log, LOG_FILE};

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mt-log-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn log_under_cap_is_appended() {
    let dir = dir("under");
    std::fs::write(dir.join(LOG_FILE), b"old\n").unwrap();
    writeln!(open_log(&dir, 100).unwrap(), "new").unwrap();
    assert_eq!(std::fs::read(dir.join(LOG_FILE)).unwrap(), b"old\nnew\n");
    assert!(!dir.join("service.log.1").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn log_over_cap_moves_to_dot_one() {
    let dir = dir("over");
    std::fs::write(dir.join("service.log.1"), b"older").unwrap();
    std::fs::write(dir.join(LOG_FILE), vec![b'x'; 101]).unwrap();
    open_log(&dir, 100).unwrap();
    assert_eq!(
        std::fs::read(dir.join("service.log.1")).unwrap(),
        vec![b'x'; 101]
    );
    assert_eq!(std::fs::metadata(dir.join(LOG_FILE)).unwrap().len(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg(unix)]
fn new_log_is_private() {
    let dir = dir("mode");
    open_log(&dir, 100).unwrap();
    let mode = std::fs::metadata(dir.join(LOG_FILE))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    let _ = std::fs::remove_dir_all(&dir);
}
