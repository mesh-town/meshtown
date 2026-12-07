use super::store::{self, HOLD_FILE};
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::real::unix_files::tests::{dir, hold};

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
