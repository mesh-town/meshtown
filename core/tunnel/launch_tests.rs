use super::args::read_token;
use super::args_tests::tempfile_dir;
use super::launch::{prepare, prepare_restore, state_path};

#[cfg(unix)]
#[test]
fn launch_token_file_0600() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile_dir("launch-mode");
    let launch = prepare(&dir, 1080, 42, &[], false).unwrap();
    let file = dir.join("tunnel.token");
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(launch.token.len(), 64);
    assert_eq!(read_token(&file).unwrap(), launch.token);
    let argv = launch.args.argv().join(" ");
    assert!(
        argv.contains(&format!("--control {}", launch.control)),
        "{argv}"
    );
    assert!(
        !argv.contains(&launch.token),
        "the token is not on the command line"
    );
}

#[test]
fn launch_replaces_old_token() {
    let dir = tempfile_dir("launch-replace");
    let first = prepare(&dir, 1080, 42, &[], false).unwrap();
    let second = prepare(&dir, 1080, 42, &[], false).unwrap();
    assert_ne!(first.token, second.token);
    let file = dir.join("tunnel.token");
    assert_eq!(read_token(&file).unwrap(), second.token);
}

#[test]
fn launch_restore_args() {
    let dir = tempfile_dir("launch-restore");
    let argv = prepare_restore(&dir).argv();
    assert!(argv.contains(&"--restore".to_string()));
    assert!(argv.contains(&state_path(&dir).to_string_lossy().into_owned()));
}

#[test]
fn stale_start_error_is_removed_before_launch() {
    let dir = tempfile_dir("launch-stale-error");
    super::launch::write_start_error(&state_path(&dir), &"old failure");
    assert_eq!(
        super::launch::read_start_error(&dir).as_deref(),
        Some("old failure")
    );
    prepare(&dir, 1080, 42, &[], false).unwrap();
    assert_eq!(super::launch::read_start_error(&dir), None);
}

#[cfg(unix)]
#[test]
fn launch_apps_file_0600() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile_dir("launch-apps-mode");
    prepare(&dir, 1080, 42, &["chrome.exe".to_string()], false).unwrap();
    let mode = std::fs::metadata(dir.join("tunnel.apps"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}
