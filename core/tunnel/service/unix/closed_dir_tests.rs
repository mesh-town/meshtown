use std::fs;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use super::{closed_to_others, is_own_copy, missing_folders, no_members};

/// A folder of one test, closed, with its real path; removed at the end.
struct Root(PathBuf);

impl Root {
    fn new(name: &str) -> Self {
        let base = std::env::temp_dir().canonicalize().unwrap();
        let path = base.join(format!("mt-closed-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        chmod(&path, 0o755);
        Self(path)
    }

    /// A new folder with `mode` at `name`; its parent must be there.
    fn dir(&self, name: &str, mode: u32) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir(&path).unwrap();
        chmod(&path, mode);
        path
    }

    fn check(&self, dir: &Path, empty: bool) -> Result<(), String> {
        closed_to_others(dir, me(), &self.0, &|_| empty).map_err(|e| format!("{e:#}"))
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn me() -> u32 {
    // SAFETY: `getuid` takes no arguments and cannot fail.
    unsafe { libc::getuid() }
}

fn refusal_of(folder: &Path) -> String {
    let path = folder.to_str().unwrap();
    format!(
        "Other users can change the folder {path}, so the VPN service was not installed. Run this command, then turn on the VPN again: sudo chown root {path} && sudo chmod go-w {path}"
    )
}

#[test]
fn a_folder_open_to_an_empty_group_is_taken() {
    let root = Root::new("empty-group");
    let dir = root.dir("libexec", 0o775);
    assert_eq!(root.check(&dir, true), Ok(()));
    for mode in [0o757, 0o777] {
        chmod(&dir, mode);
        assert_eq!(root.check(&dir, true), Err(refusal_of(&dir)), "{mode:o}");
    }
}

#[test]
fn a_folder_open_to_the_group_is_refused() {
    let root = Root::new("group");
    let dir = root.dir("libexec", 0o775);
    assert_eq!(root.check(&dir, false), Err(refusal_of(&dir)));
    // The group asked about is the group of the folder.
    let gid = fs::metadata(&dir).unwrap().gid();
    let asked = closed_to_others(&dir, me(), &root.0, &|g| g == gid);
    assert!(asked.is_ok(), "{asked:?}");
    chmod(&dir, 0o755);
    assert_eq!(root.check(&dir, false), Ok(()));
    let other = closed_to_others(&dir, me() + 1, &root.0, &|_| false);
    assert!(other.is_err());
}

#[test]
fn a_folder_with_other_characters_is_quoted_in_the_command() {
    let root = Root::new("quoted");
    let dir = root.dir("lib exec", 0o777);
    let path = dir.to_str().unwrap();
    let err = root.check(&dir, false).unwrap_err();
    let command = format!("sudo chown root '{path}' && sudo chmod go-w '{path}'");
    assert!(err.ends_with(&command), "{err}");
}

#[test]
fn who_is_in_a_group() {
    const USERS: &str = "root:x:0:0:root:/root:/bin/sh\nann:x:1000:1000::/srv/ann:/bin/sh\n";
    let empty = |group: &str, passwd: &str| no_members(group, passwd, 50);
    for group in [
        "staff:x:50:\n",
        "staff:x:50:root\n",
        "# comment\n\nann:x:1000:ann\nstaff:x:50:\n",
    ] {
        assert!(empty(group, USERS), "{group:?}");
    }
    let root_is_in = "root:x:0:50:root:/root:/bin/sh\n";
    assert!(empty("staff:x:50:\n", root_is_in));
    for group in [
        "staff:x:50:ann\n",
        "staff:x:50:root,ann\n",
        "staff:x:50:\nother:x:50:ann\n",
        "staff:x:51:\n",
        "",
        "# only a comment\n",
        "staff:x:50:\n+\n",
        "staff:x:50:\n-ann:x:7:\n",
        "staff:x:50:\n+:x:7:\n",
        "staff:x:50:\nother:x\n",
        "staff:x:50:\nother:x:many:\n",
    ] {
        assert!(!empty(group, USERS), "{group:?}");
    }
    for passwd in [
        "ann:x:1000:50::/srv/ann:/bin/sh\n",
        "",
        "+::::::\n",
        "ann:x:1000:1000::/srv/ann:/bin/sh\n+@net:x:1:1:::\n",
        "ann:x:1000:1000\n",
        "ann:x:many:1000::/srv/ann:/bin/sh\n",
        "ann:x:1000:many::/srv/ann:/bin/sh\n",
    ] {
        assert!(!empty("staff:x:50:\n", passwd), "{passwd:?}");
    }
}

#[test]
fn an_open_parent_is_refused() {
    let root = Root::new("parent");
    let above = root.dir("local", 0o775);
    let dir = root.dir("local/libexec", 0o755);
    assert_eq!(root.check(&dir, false), Err(refusal_of(&above)));
    // Of two open folders the upper one is named.
    chmod(&dir, 0o777);
    assert_eq!(root.check(&dir, false), Err(refusal_of(&above)));
    chmod(&dir, 0o755);
    // The top itself is checked too.
    chmod(&above, 0o755);
    chmod(&root.0, 0o777);
    assert_eq!(root.check(&dir, false), Err(refusal_of(&root.0)));
}

#[test]
fn a_missing_folder_is_judged_by_the_one_above() {
    let root = Root::new("missing");
    let above = root.dir("local", 0o755);
    let dir = above.join("libexec/more");
    assert_eq!(root.check(&dir, false), Ok(()));
    chmod(&above, 0o777);
    assert_eq!(root.check(&dir, false), Err(refusal_of(&above)));
    assert!(!above.join("libexec").exists());
}

#[test]
fn a_link_is_followed_to_the_real_folder() {
    let root = Root::new("link");
    let closed = root.dir("closed", 0o755);
    let open = root.dir("open", 0o777);
    let link = root.0.join("link");
    symlink(&closed, &link).unwrap();
    assert_eq!(root.check(&link, false), Ok(()));
    fs::remove_file(&link).unwrap();
    symlink("open", &link).unwrap();
    assert_eq!(root.check(&link, false), Err(refusal_of(&open)));
    // A folder reached through a link is named by its real path.
    let sub = root.dir("closed/sub", 0o777);
    fs::remove_file(&link).unwrap();
    symlink(&closed, &link).unwrap();
    assert_eq!(root.check(&link.join("sub"), false), Err(refusal_of(&sub)));
    fs::remove_file(&link).unwrap();
    symlink(root.0.join("gone"), &link).unwrap();
    let err = root.check(&link.join("sub"), false).unwrap_err();
    let want = format!(
        "The link {} points to nothing, so the VPN service was not installed.",
        link.display()
    );
    assert_eq!(err, want);
}

/// A target outside the top is checked up to `/`. The refusal names the target or a folder above it: which one
/// depends on who runs the test.
#[test]
fn a_link_out_of_the_top_is_checked_to_the_root() {
    let root = Root::new("outside");
    let far = Root::new("outside-target");
    chmod(&far.0, 0o777);
    let link = root.0.join("link");
    symlink(&far.0, &link).unwrap();
    let err = root.check(&link, false).unwrap_err();
    assert!(
        err.starts_with("Other users can change the folder /"),
        "{err}"
    );
    assert!(!err.contains(root.0.to_str().unwrap()), "{err}");
}

#[test]
fn a_chain_of_links_is_checked_at_every_step() {
    let root = Root::new("chain");
    let middle = root.dir("middle", 0o777);
    let end = root.dir("end", 0o755);
    symlink(&end, middle.join("second")).unwrap();
    let first = root.0.join("first");
    symlink(middle.join("second"), &first).unwrap();
    assert_eq!(root.check(&first, false), Err(refusal_of(&middle)));
    chmod(&middle, 0o755);
    assert_eq!(root.check(&first, false), Ok(()));
}

#[test]
fn a_loop_of_links_is_refused() {
    let root = Root::new("loop");
    let link = root.0.join("self");
    symlink(&link, &link).unwrap();
    let err = root.check(&link, false).unwrap_err();
    assert!(err.contains("has too many links"), "{err}");
    symlink("b", root.0.join("a")).unwrap();
    symlink("a", root.0.join("b")).unwrap();
    let err = root.check(&root.0.join("a"), false).unwrap_err();
    assert!(err.contains("has too many links"), "{err}");
}

#[test]
fn sixteen_links_in_a_row_are_followed_and_no_more() {
    let root = Root::new("depth");
    let mut last = root.dir("end", 0o755);
    for n in 1..=17 {
        let link = root.0.join(format!("l{n}"));
        symlink(&last, &link).unwrap();
        last = link;
    }
    assert_eq!(root.check(&root.0.join("l16"), false), Ok(()));
    assert!(root.check(&last, false).is_err());
}

#[test]
fn a_file_in_the_way_is_refused() {
    let root = Root::new("file");
    let file = root.0.join("libexec");
    fs::write(&file, "x").unwrap();
    let want = format!(
        "{} is not a folder, so the VPN service was not installed.",
        file.display()
    );
    assert_eq!(root.check(&file, false), Err(want.clone()));
    assert_eq!(root.check(&file.join("more"), false), Err(want));
}

#[test]
fn a_folder_that_cannot_be_read_is_refused() {
    let root = Root::new("unreadable");
    let dir = root.0.join("x".repeat(300));
    let err = root.check(&dir, false).unwrap_err();
    assert!(err.starts_with("Cannot check "), "{err}");
}

/// Writes `bytes` to a file of the test with `mode`.
fn file(root: &Root, name: &str, bytes: &str, mode: u32) -> String {
    let path = root.0.join(name);
    fs::write(&path, bytes).unwrap();
    chmod(&path, mode);
    path.to_str().unwrap().to_string()
}

#[test]
fn an_open_copy_is_not_own() {
    let root = Root::new("open-copy");
    let exe = file(&root, "exe", "program", 0o755);
    let copy = file(&root, "copy", "program", 0o755);
    assert!(is_own_copy(&exe, &copy, me()));
    for mode in [0o775, 0o757] {
        chmod(Path::new(&copy), mode);
        assert!(!is_own_copy(&exe, &copy, me()), "{mode:o}");
    }
}

#[test]
fn an_own_copy_is_a_regular_file_of_the_owner() {
    let root = Root::new("own-copy");
    let exe = file(&root, "exe", "program", 0o755);
    let copy = file(&root, "copy", "program", 0o755);
    let link = root.0.join("link");
    symlink(&copy, &link).unwrap();
    assert!(!is_own_copy(&exe, link.to_str().unwrap(), me()));
    assert!(!is_own_copy(&exe, &copy, me() + 1));
    let other = file(&root, "other", "another", 0o755);
    assert!(!is_own_copy(&exe, &other, me()));
    let gone = root.0.join("gone");
    assert!(!is_own_copy(&exe, gone.to_str().unwrap(), me()));
}

#[test]
fn missing_folders_from_the_top_down() {
    let root = Root::new("make");
    let dir = root.0.join("local/libexec");
    assert_eq!(missing_folders(&dir), [root.0.join("local"), dir.clone()]);
    assert!(missing_folders(&root.0).is_empty());
    // A link that points to nothing is there: nothing is made in its place.
    let link = root.0.join("link");
    symlink(root.0.join("gone"), &link).unwrap();
    assert!(missing_folders(&link).is_empty());
}
