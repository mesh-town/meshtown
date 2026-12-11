use std::os::unix::fs::PermissionsExt;

use std::time::Duration;

use super::{retry, secure_dir, wait_until};

/// A link in place of the folder is refused before any mode is set: the folder it points at is not ours.
#[test]
fn secure_dir_refuses_a_link() {
    let base = std::env::temp_dir().join(format!("mt-secure-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let real = base.join("real");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o700)).unwrap();
    let link = base.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let err = secure_dir(link.to_str().unwrap()).unwrap_err();
    assert!(err.to_string().contains("is not a folder"), "{err}");
    let mode = std::fs::metadata(&real).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700, "the folder behind the link kept its mode");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn retry_stops_at_the_first_success() {
    let mut calls = 0;
    let out = retry(3, Duration::ZERO, || {
        calls += 1;
        anyhow::ensure!(calls == 2, "not yet");
        Ok(calls)
    });
    assert_eq!(out.unwrap(), 2);
    assert_eq!(calls, 2);
}

#[test]
fn retry_returns_the_last_error() {
    let mut calls = 0;
    let out: anyhow::Result<()> = retry(3, Duration::ZERO, || {
        calls += 1;
        anyhow::bail!("failure {calls}")
    });
    assert_eq!(out.unwrap_err().to_string(), "failure 3");
}

#[test]
fn wait_until_true_on_the_third_look() {
    let mut looks = 0;
    let done = wait_until(Duration::from_secs(5), Duration::ZERO, || {
        looks += 1;
        looks == 3
    });
    assert!(done);
    assert_eq!(looks, 3);
}

#[test]
fn wait_until_gives_up_after_the_limit() {
    let done = wait_until(Duration::from_millis(20), Duration::ZERO, || false);
    assert!(!done);
}
