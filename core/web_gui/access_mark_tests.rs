//! Tests for `access_mark.rs`.

use super::*;

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("access-mark-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn absent_is_false() {
    let dir = temp_dir("absent");
    let _ = std::fs::remove_file(dir.join(ACCESS_CHOSEN_FILE_NAME));
    assert!(!is_access_chosen(Some(&dir)));
}

#[test]
fn mark_then_chosen() {
    let dir = temp_dir("mark");
    mark_access_chosen(&dir).unwrap();
    assert!(is_access_chosen(Some(&dir)));
    assert_eq!(
        std::fs::metadata(dir.join(ACCESS_CHOSEN_FILE_NAME))
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn no_dir_is_false() {
    assert!(!is_access_chosen(None));
}
