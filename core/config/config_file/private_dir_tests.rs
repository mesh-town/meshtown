//! Tests of the rights of the settings folder.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use super::*;

/// A fresh folder with mode 0755, removed on drop.
struct Loose(PathBuf);

impl Loose {
    fn new(name: &str) -> Loose {
        let dir = std::env::temp_dir().join(format!("private_dir-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        Loose(dir)
    }
}

impl Drop for Loose {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn mode_of(dir: &Path) -> u32 {
    std::fs::metadata(dir).unwrap().permissions().mode() & 0o777
}

fn lines_with(needle: &str) -> usize {
    let page = crate::node::output::log_page(0, 10_000);
    page.lines
        .iter()
        .filter(|l| l.text.contains(needle))
        .count()
}

/// The warning for `dir`: the journal is shared, so a count must name the folder.
fn loose_line(dir: &Path) -> String {
    format!(
        "directory {} is accessible to more than its owner",
        dir.display()
    )
}

#[test]
fn the_standard_dir_is_closed() {
    let dir = Loose::new("standard");
    ensure_dir_with(&dir.0, Some(&dir.0)).unwrap();
    assert_eq!(mode_of(&dir.0), 0o700);
}

#[test]
fn the_closing_is_said_once() {
    let dir = Loose::new("once");
    ensure_dir_with(&dir.0, Some(&dir.0)).unwrap();
    ensure_dir_with(&dir.0, Some(&dir.0)).unwrap();
    let line = format!(
        "directory {} was open to more than its owner; Mesh Town set it to 0700",
        dir.0.display()
    );
    assert_eq!(lines_with(&line), 1);
    assert_eq!(lines_with(&dir.0.display().to_string()), 1);
}

#[test]
fn closing_does_not_add_rights() {
    let dir = Loose::new("read-only");
    std::fs::set_permissions(&dir.0, std::fs::Permissions::from_mode(0o555)).unwrap();
    ensure_dir_with(&dir.0, Some(&dir.0)).unwrap();
    let mode = mode_of(&dir.0);
    std::fs::set_permissions(&dir.0, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(mode, 0o500);
    let line = format!(
        "directory {} was open to more than its owner; Mesh Town set it to 0500",
        dir.0.display()
    );
    assert_eq!(lines_with(&line), 1);
}

#[test]
fn another_dir_keeps_its_mode() {
    let dir = Loose::new("another");
    let standard = dir.0.join("meshtown");
    ensure_dir_with(&dir.0, Some(&standard)).unwrap();
    assert_eq!(mode_of(&dir.0), 0o755);
    assert_eq!(lines_with(&loose_line(&dir.0)), 1);
}

#[test]
fn a_link_in_the_place_of_the_standard_dir_is_left_alone() {
    let target = Loose::new("target");
    let holder = Loose::new("holder");
    let link = holder.0.join("meshtown");
    std::os::unix::fs::symlink(&target.0, &link).unwrap();
    ensure_dir_with(&link, Some(&link)).unwrap();
    assert_eq!(mode_of(&target.0), 0o755);
    assert_eq!(lines_with(&loose_line(&link)), 1);
}

/// `/usr` belongs to the system: only its owner can change its mode.
#[test]
fn a_dir_that_cannot_be_closed_is_warned() {
    // SAFETY: `geteuid` has no preconditions.
    let me = unsafe { libc::geteuid() };
    let dir = Path::new("/usr");
    if me == 0 || std::fs::metadata(dir).unwrap().uid() == me {
        return;
    }
    ensure_dir_with(dir, Some(dir)).unwrap();
    assert_eq!(
        lines_with("directory /usr is accessible to more than its owner"),
        1
    );
}
