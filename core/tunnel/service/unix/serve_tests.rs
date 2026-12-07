use std::path::PathBuf;
use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio_util::sync::CancellationToken;

use super::{accept_loop, admits, read_users, sys, USERS_FILE};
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

/// A service on a socket in `dir`; the token stops it.
fn start(dir: &std::path::Path) -> (PathBuf, CancellationToken) {
    let socket = dir.join("s.sock");
    let listener = sys::bind(&socket).unwrap();
    let sessions = Arc::new(Sessions::new(SystemRunner));
    let stop = CancellationToken::new();
    crate::node::output::spawn(accept_loop(
        listener,
        dir.to_path_buf(),
        sessions,
        stop.clone(),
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

/// Root is let in by rule, so a test of a refusal has no user to refuse when it runs as root.
fn is_root() -> bool {
    my_uid() == 0
}

#[tokio::test]
async fn unlisted_uid_gets_error_line() {
    if is_root() {
        return;
    }
    let dir = dir("unlisted");
    let (socket, stop) = start(&dir);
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
    if is_root() {
        return;
    }
    let dir = dir("perconn");
    let (socket, stop) = start(&dir);
    assert_eq!(ask(&socket, "status").await, error_line(NOT_ALLOWED));
    std::fs::write(dir.join(USERS_FILE), format!("{}\n", my_uid())).unwrap();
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
    assert!(answer.contains(r#""proto":4"#), "{answer}");
    stop.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn accept_loop_returns_on_stop() {
    let dir = dir("stop");
    let listener = sys::bind(&dir.join("s.sock")).unwrap();
    let sessions = Arc::new(Sessions::new(SystemRunner));
    let stop = CancellationToken::new();
    let looped =
        crate::node::output::spawn(accept_loop(listener, dir.clone(), sessions, stop.clone()));
    stop.cancel();
    let done = tokio::time::timeout(std::time::Duration::from_secs(5), looped).await;
    assert!(done.is_ok(), "the loop kept running after the stop");
    let _ = std::fs::remove_dir_all(&dir);
}
