//! Tests of the directory write probe.

use super::*;

#[test]
fn probe_creates_a_private_dir() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("state_probe-private-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    probe_write(&dir).unwrap();

    let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700);
    assert_eq!(
        std::fs::read_dir(&dir).unwrap().count(),
        0,
        "a trial file stays"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
