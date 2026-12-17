//! Tests of the C interface on the host: start, stop, refusals.

use std::ffi::{c_char, CStr, CString};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{meshtown_start, meshtown_stop, meshtown_version};

/// The node is one per process: tests take turns.
static SERIAL: Mutex<()> = Mutex::new(());

/// A fresh directory with a settings file: the page on loopback at a free port, no checks, no SOCKS.
fn node_dir(tag: &str) -> (PathBuf, u16) {
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("free port");
        l.local_addr().expect("address").port()
    };
    let dir = std::env::temp_dir().join(format!("mesh-ffi-{tag}-{}-{port}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temporary directory");
    let text = format!(
        r#"{{"config":{{"version":1,"web":{{"access":"localhost","port":{port}}},"socks":{{"enabled":false}},"checks":{{"enabled":false}}}}}}"#
    );
    std::fs::write(dir.join("config.json"), text).expect("settings file");
    (dir, port)
}

fn path_of(dir: &std::path::Path) -> CString {
    CString::new(dir.join("config.json").to_str().expect("utf-8")).expect("no NUL")
}

/// `GET /api/state` with the token from the file; the status code.
fn state_code(dir: &std::path::Path, port: u16) -> Option<u16> {
    let token = std::fs::read_to_string(dir.join("web-token")).ok()?;
    let mut s = TcpStream::connect(("127.0.0.1", port)).ok()?;
    let req = format!(
        "GET /api/state HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Meshtown-Token: {}\r\nConnection: close\r\n\r\n",
        token.trim()
    );
    s.write_all(req.as_bytes()).ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    out.split_whitespace().nth(1)?.parse().ok()
}

fn stop_in_time() {
    let t = Instant::now();
    assert_eq!(meshtown_stop(), 0);
    assert!(t.elapsed() < Duration::from_secs(3), "stop took too long");
}

#[test]
fn start_then_stop() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, port) = node_dir("basic");
    assert_eq!(meshtown_start(path_of(&dir).as_ptr()), 0);
    assert_eq!(state_code(&dir, port), Some(200));
    stop_in_time();
}

#[test]
fn second_start_is_refused() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, _) = node_dir("second");
    let path = path_of(&dir);
    assert_eq!(meshtown_start(path.as_ptr()), 0);
    assert_eq!(meshtown_start(path.as_ptr()), -1);
    stop_in_time();
    assert_eq!(meshtown_start(path.as_ptr()), 0);
    stop_in_time();
}

#[test]
fn null_or_bad_path_is_refused() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(meshtown_start(std::ptr::null()), -2);
    let bad = CString::new("/nonexistent-meshtown-dir/config.json").expect("no NUL");
    assert_eq!(meshtown_start(bad.as_ptr()), -2);
}

#[test]
fn stop_without_start_is_ok() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(meshtown_stop(), 0);
}

#[test]
fn version_is_cargo_version() {
    let text = unsafe { CStr::from_ptr(meshtown_version() as *const c_char) };
    assert_eq!(text.to_str().expect("utf-8"), env!("CARGO_PKG_VERSION"));
}

#[test]
fn no_tasks_left_after_stop() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, _) = node_dir("tasks");
    // The first run of a process may start tasks that live as long as the process (with the `tunnel` feature,
    // the tunnel controller loop: it starts once and its handle is a process global). They are not the node's,
    // so the first run is a warm-up and the second one is measured.
    for _ in 0..2 {
        assert_eq!(meshtown_start(path_of(&dir).as_ptr()), 0);
        stop_in_time();
    }
    let before = crate::runner::TASKS[0].load(Ordering::SeqCst);
    let after = crate::runner::TASKS[1].load(Ordering::SeqCst);
    assert!(
        after <= before,
        "tasks alive: {before} before, {after} after"
    );
}

#[test]
fn key_variables_are_removed() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, _) = node_dir("env");
    std::env::set_var("MESHTOWN_KEY", "x");
    std::env::set_var("MESHTOWN_INVITE", "y");
    assert_eq!(meshtown_start(path_of(&dir).as_ptr()), 0);
    assert!(std::env::var_os("MESHTOWN_KEY").is_none());
    assert!(std::env::var_os("MESHTOWN_INVITE").is_none());
    stop_in_time();
}
