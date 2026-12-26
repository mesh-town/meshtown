//! Tests of the log files in the support report: which files, the order, the masking, the limit and the parts.

use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use http_body_util::BodyExt;

use super::*;

const INVITE: &str = "mesh-invite2-MFRGGZDFMZTWQ2LK";
const RAW_KEY: &str = "mesh2-MFRGGZDFMZTWQ2LKNNWG23TPOBYXE43UOV3HO6DZPI";
/// A live page key that no other rule masks.
const LIVE: &str = "live-page-key-of-this-run";
const ALL: u64 = u64::MAX;

/// A new empty folder, removed on drop.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("support-log-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir.canonicalize().unwrap())
    }

    fn file(&self, name: &str, text: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn parts_of(files: &[PathBuf], limit: u64) -> Vec<String> {
    let mut parts = Vec::new();
    write_logs(files, LIVE, limit, &mut |part| {
        parts.push(part);
        true
    });
    parts
}

fn text_of(files: &[PathBuf], limit: u64) -> String {
    parts_of(files, limit).concat()
}

/// 1 MB of numbered lines.
fn long_text() -> String {
    (0..16_384)
        .map(|i| format!("line {i:05} {}\n", "x".repeat(52)))
        .collect()
}

#[test]
fn no_node_log_gives_no_files() {
    let dir = Dir::new();
    assert!(log_files(&dir.0).is_empty());
    dir.file("node.old.log", b"old\n");
    assert!(log_files(&dir.0).is_empty());
}

#[test]
fn a_folder_is_not_a_log_file() {
    let dir = Dir::new();
    std::fs::create_dir(dir.0.join("node.log")).unwrap();
    dir.file("node.old.log", b"old\n");
    assert!(log_files(&dir.0).is_empty());
    std::fs::remove_dir(dir.0.join("node.log")).unwrap();
    std::fs::remove_file(dir.0.join("node.old.log")).unwrap();
    std::fs::create_dir(dir.0.join("node.old.log")).unwrap();
    let current = dir.file("node.log", b"new\n");
    assert_eq!(log_files(&dir.0), vec![current]);
}

#[test]
fn old_log_comes_first() {
    let dir = Dir::new();
    let current = dir.file("node.log", b"new\n");
    let old = dir.file("node.old.log", b"old\n");
    let files = log_files(&dir.0);
    assert_eq!(files, vec![old, current]);
    assert_eq!(
        text_of(&files, ALL),
        "-- node.old.log --\nold\n-- node.log --\nnew\n"
    );
}

#[cfg(unix)]
#[test]
fn old_log_is_next_to_the_real_file() {
    let (folder, real) = (Dir::new(), Dir::new());
    let current = real.file("node.log", b"new\n");
    let old = real.file("node.old.log", b"old\n");
    std::os::unix::fs::symlink(&current, folder.0.join("node.log")).unwrap();
    assert_eq!(log_files(&folder.0), vec![old, current]);
}

#[test]
fn every_line_is_masked() {
    let dir = Dir::new();
    let secrets = [INVITE, RAW_KEY, "shortpagekey123", LIVE];
    let text = format!(
        "plain start\ninvite {INVITE}\nkey {RAW_KEY}\nopen /?token=shortpagekey123\nlive {LIVE}\nplain end\n"
    );
    dir.file("node.old.log", text.as_bytes());
    dir.file("node.log", text.as_bytes());
    let out = text_of(&log_files(&dir.0), ALL);
    for secret in secrets {
        assert!(!out.contains(secret), "{secret}: {out}");
    }
    assert_eq!(out.matches("plain start\n").count(), 2, "{out}");
    assert_eq!(out.matches("plain end\n").count(), 2, "{out}");
}

#[test]
fn long_file_starts_at_a_whole_line() {
    let dir = Dir::new();
    let file = dir.file("node.log", b"first\nsecond\nthird\n");
    // The limit starts in the middle of "second".
    assert_eq!(
        text_of(std::slice::from_ref(&file), 9),
        "-- node.log --\n(the first 13 bytes of this file are not in the report)\nthird\n"
    );
    // The limit starts exactly at "second".
    assert_eq!(
        text_of(&[file], 13),
        "-- node.log --\n(the first 6 bytes of this file are not in the report)\nsecond\nthird\n"
    );
}

#[test]
fn secret_on_the_cut_is_not_shown() {
    let dir = Dir::new();
    let text = format!("invite {INVITE}\nlast\n");
    let file = dir.file("node.log", text.as_bytes());
    let out = text_of(&[file], 14);
    assert!(!out.contains("WQ2LK"), "{out}");
    assert!(out.ends_with("not in the report)\nlast\n"), "{out}");
}

#[test]
fn file_of_exactly_the_limit_is_whole() {
    let dir = Dir::new();
    let file = dir.file("node.log", b"first\nsecond\n");
    assert_eq!(text_of(&[file], 13), "-- node.log --\nfirst\nsecond\n");
}

#[test]
fn last_line_without_newline_is_kept_and_masked() {
    let dir = Dir::new();
    let old = dir.file("node.old.log", format!("tail {INVITE}").as_bytes());
    let current = dir.file("node.log", b"new\n");
    assert_eq!(
        text_of(&[old, current], ALL),
        "-- node.old.log --\ntail <redacted>\n-- node.log --\nnew\n"
    );
}

#[test]
fn bad_utf8_does_not_stop_the_report() {
    let dir = Dir::new();
    let file = dir.file("node.log", b"bad \xff\xfe bytes\nnext\n");
    let out = text_of(&[file], ALL);
    assert!(out.contains("bad \u{fffd}\u{fffd} bytes\nnext\n"), "{out}");
}

#[test]
fn unreadable_file_does_not_stop_the_next_one() {
    let dir = Dir::new();
    let gone = dir.0.join("node.old.log");
    let current = dir.file("node.log", b"new\n");
    let out = text_of(&[gone, current], ALL);
    assert!(
        out.contains("(could not read the rest of this file: "),
        "{out}"
    );
    assert!(out.ends_with("-- node.log --\nnew\n"), "{out}");
}

#[test]
fn growth_after_opening_is_not_sent() {
    let dir = Dir::new();
    let file = dir.file("node.log", long_text().as_bytes());
    let mut out = String::new();
    write_logs(std::slice::from_ref(&file), LIVE, ALL, &mut |part| {
        if out.is_empty() {
            let mut grow = std::fs::OpenOptions::new()
                .append(true)
                .open(&file)
                .unwrap();
            grow.write_all(b"written later\n").unwrap();
        }
        out.push_str(&part);
        true
    });
    assert!(out.contains("line 16383 "));
    assert!(!out.contains("written later"));
}

#[test]
fn closed_receiver_stops_the_reading() {
    let dir = Dir::new();
    let file = dir.file("node.log", long_text().as_bytes());
    let mut calls = 0;
    write_logs(&[file.clone(), file], LIVE, ALL, &mut |_| {
        calls += 1;
        false
    });
    assert_eq!(calls, 1);
}

#[test]
fn closed_receiver_stops_at_the_note_and_at_the_header() {
    let dir = Dir::new();
    let long = dir.file("node.log", long_text().as_bytes());
    // Each name makes a header of a whole part, so the header itself is sent.
    let named = dir.0.join("n".repeat(200));
    let mut calls = 0;
    let mut send = |_: String| {
        calls += 1;
        false
    };
    let mut parts = Parts {
        buf: "x".repeat(PART - 20),
        send: &mut send,
    };
    assert!(!write_file(&named, LIVE, ALL, &mut parts));
    parts.buf = "x".repeat(PART - 30);
    assert!(!write_file(&long, LIVE, 100, &mut parts));
    assert_eq!(calls, 2);
}

#[test]
fn parts_are_small() {
    let dir = Dir::new();
    let file = dir.file("node.log", long_text().as_bytes());
    let parts = parts_of(&[file], ALL);
    assert!(parts.len() > 8, "{}", parts.len());
    assert!(parts.iter().all(|p| p.len() <= 128 * 1024));
    assert_eq!(parts.concat(), format!("-- node.log --\n{}", long_text()));
}

#[test]
fn limit_is_16_mb() {
    assert_eq!(LIMIT, 16 * 1024 * 1024);
}

#[tokio::test]
async fn log_body_sends_the_last_16_mb_in_full() {
    let dir = Dir::new();
    let path = dir.0.join("node.log");
    let mut file = File::create(&path).unwrap();
    file.set_len(LIMIT).unwrap();
    file.seek(SeekFrom::End(0)).unwrap();
    write!(file, "\n{}live {LIVE}\n", long_text()).unwrap();
    drop(file);
    let body = log_body("head\n".into(), vec![path], LIVE.into());
    // A slow client: the reader must wait for it and lose no part.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let bytes = body.collect().await.unwrap().to_bytes();
    let want = format!(
        "head\n-- node.log --\n(the first 16777217 bytes of this file are not in the report)\n{}live <redacted>\n",
        long_text()
    );
    assert!(
        bytes == want.as_bytes(),
        "{} bytes, want {}",
        bytes.len(),
        want.len()
    );
}
