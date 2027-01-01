//! The folder of the service program: only root may change it, or a folder above it. The installer checks this
//! before it changes the system, and it takes a copy of the program as its own only when the copy is closed too.

use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use anyhow::Context;

use crate::tunnel::elevate::shell_quote;
use crate::tunnel::service::unix::sys_files::{same_bytes, secure_dir};

/// How many links inside links are followed.
const LINK_DEPTH: u32 = 16;
const WRITE_GROUP: u32 = 0o020;
const WRITE_OTHERS: u32 = 0o002;

/// The end of every refusal.
const REFUSED: &str = "so the VPN service was not installed.";

/// What the check of a folder takes as given. In the real install `owner` is 0 and `top` is `/`.
struct Rules<'a> {
    owner: u32,
    top: &'a Path,
    group_is_empty: &'a dyn Fn(u32) -> bool,
}

/// The folder of the file `file`.
pub(in crate::tunnel::service) fn folder_of(file: &str) -> &Path {
    Path::new(file).parent().unwrap_or(Path::new("/"))
}

/// Refuses when somebody else than `owner` can change `dir` or a folder from `top` down to it, as written or
/// behind a link. A group may write only when `group_is_empty` says it has nobody. A folder that is not there
/// yet is judged by the folders above it.
pub(in crate::tunnel::service) fn closed_to_others(
    dir: &Path,
    owner: u32,
    top: &Path,
    group_is_empty: &dyn Fn(u32) -> bool,
) -> anyhow::Result<()> {
    let rules = Rules {
        owner,
        top,
        group_is_empty,
    };
    rules.walk(dir, 0).map(drop)
}

impl Rules<'_> {
    /// Checks the path from the top down; `false` when a part of it is not there.
    fn walk(&self, path: &Path, links: u32) -> anyhow::Result<bool> {
        let under = path.starts_with(self.top);
        let mut steps: Vec<&Path> = path
            .ancestors()
            .take_while(|p| !under || p.starts_with(self.top))
            .collect();
        steps.reverse();
        for step in steps {
            if !self.step(step, links)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn step(&self, path: &Path, links: u32) -> anyhow::Result<bool> {
        let meta = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => {
                return Err(e)
                    .with_context(|| format!("Cannot check {}, {REFUSED}", path.display()))
            }
        };
        if meta.file_type().is_symlink() {
            return self.link(path, links).map(|()| true);
        }
        anyhow::ensure!(
            meta.is_dir(),
            "{} is not a folder, {REFUSED}",
            path.display()
        );
        self.folder(path, &meta).map(|()| true)
    }

    /// Checks the way to what the link points at.
    fn link(&self, path: &Path, links: u32) -> anyhow::Result<()> {
        anyhow::ensure!(
            links < LINK_DEPTH,
            "{} has too many links, {REFUSED}",
            path.display()
        );
        let target = fs::read_link(path)
            .with_context(|| format!("Cannot check {}, {REFUSED}", path.display()))?;
        let target = path.parent().unwrap_or(Path::new("/")).join(target);
        anyhow::ensure!(
            self.walk(&target, links + 1)?,
            "The link {} points to nothing, {REFUSED}",
            path.display()
        );
        Ok(())
    }

    fn folder(&self, path: &Path, meta: &fs::Metadata) -> anyhow::Result<()> {
        let mode = meta.mode();
        let group_may = mode & WRITE_GROUP == 0 || (self.group_is_empty)(meta.gid());
        let closed = meta.uid() == self.owner && mode & WRITE_OTHERS == 0 && group_may;
        anyhow::ensure!(closed, "{}", open_folder_text(path));
        Ok(())
    }
}

/// What the person reads about a folder that others can change; it names the real folder.
fn open_folder_text(path: &Path) -> String {
    let real = fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
    let real = real.to_string_lossy();
    let word = word(&real);
    format!(
        "Other users can change the folder {real}, {REFUSED} Run this command, then turn on the VPN again: sudo chown root {word} && sudo chmod go-w {word}"
    )
}

/// A shell word: as it is when it has only plain characters, else in single quotes.
fn word(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
    match text.chars().all(plain) {
        true => text.to_string(),
        false => shell_quote(text),
    }
}

/// Whether the text of `/etc/group` and `/etc/passwd` shows that the group `gid` has nobody but root. A line
/// that cannot be read, an empty file and a group that is not listed give `false`.
#[cfg(any(target_os = "linux", test))]
pub(in crate::tunnel::service) fn no_members(group: &str, passwd: &str, gid: u32) -> bool {
    let (Some(groups), Some(users)) = (entries(group, 4), entries(passwd, 7)) else {
        return false;
    };
    let number = |text: &str| text.parse::<u32>().ok();
    let mut listed = false;
    for line in &groups {
        let Some(id) = number(line[2]) else {
            return false;
        };
        let only_root = line[3].split(',').all(|m| matches!(m.trim(), "" | "root"));
        if id == gid && !only_root {
            return false;
        }
        listed |= id == gid;
    }
    let primary_of_nobody = users.iter().all(|line| {
        let (uid, primary) = (number(line[2]), number(line[3]));
        matches!((uid, primary), (Some(uid), Some(primary)) if uid == 0 || primary != gid)
    });
    listed && primary_of_nobody
}

/// The fields of every entry; `None` when there is no entry or a line does not have `fields` fields.
#[cfg(any(target_os = "linux", test))]
fn entries(text: &str, fields: usize) -> Option<Vec<Vec<&str>>> {
    let lines = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let all: Vec<Vec<&str>> = lines
        .map(|l| {
            let parts: Vec<&str> = l.split(':').collect();
            let plain = !l.starts_with(['+', '-']) && parts.len() == fields;
            plain.then_some(parts)
        })
        .collect::<Option<_>>()?;
    (!all.is_empty()).then_some(all)
}

/// Whether `helper` is a copy of `exe` that only `owner` can change: a regular file, not a link.
pub(in crate::tunnel::service) fn is_own_copy(exe: &str, helper: &str, owner: u32) -> bool {
    let closed = fs::symlink_metadata(helper).is_ok_and(|meta| {
        meta.is_file() && meta.uid() == owner && meta.mode() & (WRITE_GROUP | WRITE_OTHERS) == 0
    });
    closed && same_bytes(exe, helper).unwrap_or(false)
}

/// The folders of `dir` that are not there, the top one first.
fn missing_folders(dir: &Path) -> Vec<&Path> {
    let gone =
        |p: &&Path| fs::symlink_metadata(p).is_err_and(|e| e.kind() == io::ErrorKind::NotFound);
    let mut missing: Vec<&Path> = dir.ancestors().take_while(gone).collect();
    missing.reverse();
    missing
}

/// Makes the missing folders of `dir` one by one, each as root's closed folder. A folder that is there stays
/// as it is.
pub(in crate::tunnel::service) fn make_missing_folders(dir: &Path) -> anyhow::Result<()> {
    for folder in missing_folders(dir) {
        secure_dir(&folder.to_string_lossy())?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "closed_dir_tests.rs"]
mod tests;
