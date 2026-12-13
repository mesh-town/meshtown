use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio_util::sync::CancellationToken;

use super::{accept_loop, admits, read_users, start_up, sys, Steps, USERS_FILE};
use crate::tunnel::service::proto::{error_line, NOT_ALLOWED};
use crate::tunnel::service::real::SystemRunner;
use crate::tunnel::service::session::Sessions;

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mt-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn my_uid() -> u32 {
    // SAFETY: `getuid` has no arguments and cannot fail.
    unsafe { libc::getuid() }
}

/// A uid that is not root, not the test user, and not on any list.
const STRANGER: u32 = 54_321;

/// The peer of a connection with the uid replaced by `STRANGER`.
fn stranger(stream: &UnixStream) -> Option<(u32, u32)> {
    sys::peer(stream).map(|(_, pid)| (STRANGER, pid))
}

/// A service on a socket in `dir`; the token stops it.
fn start(dir: &std::path::Path) -> (PathBuf, CancellationToken) {
    start_with(dir, sys::peer)
}

/// A service that sees every client as `STRANGER`, also when the test runs as root.
fn start_as_stranger(dir: &std::path::Path) -> (PathBuf, CancellationToken) {
    start_with(dir, stranger)
}

fn start_with(dir: &std::path::Path, peer: super::Peer) -> (PathBuf, CancellationToken) {
    let socket = dir.join("s.sock");
    let listener = sys::bind(&socket).unwrap();
    let sessions = Arc::new(Sessions::new(SystemRunner));
    let stop = CancellationToken::new();
    crate::node::output::spawn(accept_loop(
        listener,
        dir.to_path_buf(),
        sessions,
        stop.clone(),
        peer,
    ));
    (socket, stop)
}

async fn ask(socket: &std::path::Path, line: &str) -> String {
    let mut stream = UnixStream::connect(socket).await.unwrap();
    let _ = stream.write_all(format!("{line}\n").as_bytes()).await;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer.trim_end().to_string()
}

#[test]
fn admits_root_and_listed_uid() {
    assert!(admits(0, &[]));
    assert!(admits(501, &[502, 501]));
    assert!(!admits(501, &[]));
    assert!(!admits(501, &[502]));
    let dir = dir("users");
    std::fs::write(dir.join(USERS_FILE), "501\n\n x\n 502 \n").unwrap();
    assert_eq!(read_users(&dir), vec![501, 502]);
    assert_eq!(read_users(&dir.join("none")), Vec::<u32>::new());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn unlisted_uid_gets_error_line() {
    let dir = dir("unlisted");
    let (socket, stop) = start_as_stranger(&dir);
    let answer = ask(&socket, "status").await;
    assert_eq!(answer, error_line(NOT_ALLOWED));
    assert_eq!(
        answer,
        r#"{"error":"this user may not use the tunnel service"}"#
    );
    stop.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn users_file_read_per_connection() {
    let dir = dir("perconn");
    let (socket, stop) = start_as_stranger(&dir);
    assert_eq!(ask(&socket, "status").await, error_line(NOT_ALLOWED));
    std::fs::write(dir.join(USERS_FILE), format!("{STRANGER}\n")).unwrap();
    assert!(ask(&socket, "status").await.contains(r#""state":"off""#));
    std::fs::write(dir.join(USERS_FILE), "").unwrap();
    assert_eq!(ask(&socket, "status").await, error_line(NOT_ALLOWED));
    stop.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn serves_status_over_socket() {
    let dir = dir("status");
    std::fs::write(dir.join(USERS_FILE), format!("{}\n", my_uid())).unwrap();
    let (socket, stop) = start(&dir);
    let answer = ask(&socket, "status").await;
    assert!(answer.contains(r#""state":"off""#), "{answer}");
    assert!(answer.contains(r#""proto":5"#), "{answer}");
    stop.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn accept_loop_returns_on_stop() {
    let dir = dir("stop");
    let listener = sys::bind(&dir.join("s.sock")).unwrap();
    let sessions = Arc::new(Sessions::new(SystemRunner));
    let stop = CancellationToken::new();
    let looped = crate::node::output::spawn(accept_loop(
        listener,
        dir.clone(),
        sessions,
        stop.clone(),
        sys::peer,
    ));
    stop.cancel();
    let done = tokio::time::timeout(std::time::Duration::from_secs(5), looped).await;
    assert!(done.is_ok(), "the loop kept running after the stop");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Steps that write their name into a log; `bind` fails when `bind_fails` is set.
struct Recorded {
    log: Mutex<Vec<&'static str>>,
    bind_fails: bool,
    dir: PathBuf,
}

impl Recorded {
    fn new(name: &str, bind_fails: bool) -> Arc<Self> {
        Arc::new(Self {
            log: Mutex::new(Vec::new()),
            bind_fails,
            dir: dir(name),
        })
    }

    fn note(&self, step: &'static str) {
        self.log.lock().unwrap().push(step);
    }

    fn seen(&self) -> Vec<&'static str> {
        self.log.lock().unwrap().clone()
    }
}

impl Steps for Recorded {
    fn restore_dns(&self) {
        self.note("dns");
    }

    fn arm_hold(&self) {
        self.note("hold");
    }

    fn restore_route(&self) {
        self.note("route");
    }

    fn bind(&self) -> anyhow::Result<tokio::net::UnixListener> {
        self.note("bind");
        anyhow::ensure!(!self.bind_fails, "no socket");
        Ok(sys::bind(&self.dir.join("s"))?)
    }
}

#[tokio::test]
async fn run_arms_the_hold_before_the_route_and_the_socket() {
    let steps = Recorded::new("order", false);
    let listener = start_up(steps.clone()).await;
    assert!(listener.is_ok());
    assert_eq!(steps.seen(), ["dns", "hold", "route", "bind"]);
}

#[tokio::test]
async fn a_socket_that_fails_after_the_wall_is_an_error_and_the_wall_stays() {
    let steps = Recorded::new("nobind", true);
    let err = start_up(steps.clone()).await.unwrap_err();
    assert!(format!("{err:#}").contains("no socket"));
    // The log ends at `bind`: no step takes the wall down.
    assert_eq!(steps.seen(), ["dns", "hold", "route", "bind"]);
}
