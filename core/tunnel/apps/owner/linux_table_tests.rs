//! The Linux tables: rows of `/proc/net/*` and the search through `<root>/<pid>/fd`, on a folder of our own.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

const HEADER: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";

fn row(local: &str, inode: u64) -> String {
    format!("   0: {local} 00000000:0000 01 00000000:00000000 00:00000000 00000000  1000        0 {inode} 1 0000 100 0 0 10 0\n")
}

/// A folder of our own under the system temporary folder, removed when dropped.
struct Root(std::path::PathBuf);

impl Root {
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn root() -> Root {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("meshtown-proc-{}-{id}", std::process::id()));
    fs::create_dir_all(dir.join("net")).unwrap();
    Root(dir)
}

fn table(root: &Path, name: &str, rows: &[String]) {
    fs::write(
        root.join("net").join(name),
        format!("{HEADER}{}", rows.concat()),
    )
    .unwrap();
}

fn process(root: &Path, pid: u32, inode: u64, exe: &str) {
    let fd = root.join(pid.to_string()).join("fd");
    fs::create_dir_all(&fd).unwrap();
    symlink(format!("socket:[{inode}]"), fd.join("7")).unwrap();
    symlink(exe, root.join(pid.to_string()).join("exe")).unwrap();
}

fn src(ip: [u8; 4], port: u16) -> SocketAddr {
    (ip, port).into()
}

#[test]
fn parses_v4_row() {
    let rows = parse_table(&format!("{HEADER}{}", row("0100007F:1F90", 4242)));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].addr, IpAddr::from([127, 0, 0, 1]));
    assert_eq!((rows[0].port, rows[0].pid), (8080, 4242));
}

#[test]
fn parses_v6_and_mapped_row() {
    let local = "0000000000000000FFFF00000200000A:1F90";
    let rows = parse_table(&format!("{HEADER}{}", row(local, 9)));
    assert_eq!(rows[0].addr, "::ffff:10.0.0.2".parse::<IpAddr>().unwrap());
    assert_eq!(pick_owner(src([10, 0, 0, 2], 8080), &rows), Some(9));
}

#[test]
fn udp_wildcard_matches_port() {
    let dir = root();
    table(dir.path(), "udp", &[row("00000000:1F90", 55)]);
    process(dir.path(), 300, 55, "/usr/bin/dig");
    let found = image_of(dir.path(), src([10, 0, 0, 2], 8080), Proto::Udp);
    assert_eq!(found.as_deref(), Some("/usr/bin/dig"));
}

#[test]
fn skips_header_and_bad_rows() {
    let bad = [
        "garbage\n".to_string(),
        row("0100007F:1F90", 0),
        row("ZZ:1F90", 5),
    ];
    let text = format!("{HEADER}{}", bad.concat());
    assert!(parse_table(&text).is_empty());
    assert!(parse_table("").is_empty());
}

#[test]
fn finds_pid_by_socket_inode() {
    let dir = root();
    process(dir.path(), 4321, 12345, "/usr/bin/curl");
    assert_eq!(pid_of_inode(dir.path(), 12345), Some(4321));
    table(dir.path(), "tcp", &[row("0100007F:1F90", 12345)]);
    let found = image_of(dir.path(), src([127, 0, 0, 1], 8080), Proto::Tcp);
    assert_eq!(found.as_deref(), Some("/usr/bin/curl"));
}

#[test]
fn no_owner_when_inode_absent() {
    let dir = root();
    process(dir.path(), 4321, 999, "/usr/bin/curl");
    table(dir.path(), "tcp", &[row("0100007F:1F90", 12345)]);
    assert_eq!(pid_of_inode(dir.path(), 12345), None);
    assert_eq!(
        image_of(dir.path(), src([127, 0, 0, 1], 8080), Proto::Tcp),
        None
    );
    assert_eq!(
        image_of(dir.path(), src([127, 0, 0, 1], 1), Proto::Tcp),
        None
    );
}

#[test]
fn skips_pid_that_left() {
    let dir = root();
    fs::create_dir(dir.path().join("100")).unwrap();
    fs::create_dir_all(dir.path().join("101/fd")).unwrap();
    fs::create_dir(dir.path().join("self")).unwrap();
    process(dir.path(), 102, 77, "/usr/bin/wget");
    assert_eq!(pid_of_inode(dir.path(), 77), Some(102));
}

#[test]
fn exe_drops_deleted_suffix() {
    let dir = root();
    process(dir.path(), 5, 1, "/usr/bin/curl (deleted)");
    assert_eq!(exe_of(dir.path(), 5).as_deref(), Some("/usr/bin/curl"));
    assert_eq!(exe_of(dir.path(), 6), None);
}

#[test]
fn image_of_reads_v6_tables() {
    // A dual-stack socket (Java, `::` for UDP) appears only in `tcp6` and `udp6`.
    let dir = root();
    table(
        dir.path(),
        "tcp6",
        &[row("0000000000000000FFFF00000200000A:1F90", 31)],
    );
    table(
        dir.path(),
        "udp6",
        &[row("00000000000000000000000000000000:1F91", 32)],
    );
    process(dir.path(), 400, 31, "/usr/bin/java");
    process(dir.path(), 401, 32, "/usr/bin/dig");
    let tcp = image_of(dir.path(), src([10, 0, 0, 2], 8080), Proto::Tcp);
    assert_eq!(tcp.as_deref(), Some("/usr/bin/java"));
    let udp = image_of(dir.path(), src([10, 0, 0, 2], 8081), Proto::Udp);
    assert_eq!(udp.as_deref(), Some("/usr/bin/dig"));
}
