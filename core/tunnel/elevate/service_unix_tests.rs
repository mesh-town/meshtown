use std::io::{self, ErrorKind};
use std::time::Duration;

use super::super::command::ElevateError;
use super::super::service::{
    next_step, start_with, Machine, PipeOpen, ServiceState, Step, BUSY_TRIES, NOT_SERVICE,
    NOT_STARTED, WAIT_STEP,
};
use super::{answer_of, classify, connect_patiently, install_checked, outdated, Answer, Peer, Raw};
use crate::tunnel::service::proto::PROTO;

const PID: u32 = 4242;

fn connected(euid: u32, answer: Answer) -> Raw {
    let peer = Peer::Connected {
        pid: PID,
        euid,
        answer,
    };
    Raw {
        peer,
        loaded: false,
        unit: false,
    }
}

fn missing(loaded: bool, unit: bool) -> Raw {
    Raw {
        peer: Peer::Missing,
        loaded,
        unit,
    }
}

/// A machine that looks the same every time and counts what is done to it.
struct Fake {
    raw: Raw,
    now: Duration,
    installs: u32,
    sent: Vec<String>,
}

impl Fake {
    fn new(raw: Raw) -> Self {
        Self {
            raw,
            now: Duration::ZERO,
            installs: 0,
            sent: Vec::new(),
        }
    }
}

impl Machine for Fake {
    fn look(&mut self) -> (PipeOpen, ServiceState) {
        classify(self.raw)
    }

    fn send(&mut self, line: &str) -> Result<(), ElevateError> {
        self.sent.push(line.to_string());
        Ok(())
    }

    fn install(&mut self) -> Result<(), ElevateError> {
        self.installs += 1;
        Ok(())
    }

    fn elapsed(&self) -> Duration {
        self.now
    }

    fn pause(&mut self) {
        self.now += WAIT_STEP;
    }
}

#[test]
fn not_root_peer_fails() {
    let mut m = Fake::new(connected(1000, Answer::Version(PROTO)));
    let err = start_with(&mut m, "start {}").unwrap_err();
    assert!(err.to_string().contains(NOT_SERVICE), "{err}");
    assert!(m.sent.is_empty());
    assert_eq!(m.installs, 0);
}

#[test]
fn old_proto_asks_install_once() {
    let mut m = Fake::new(connected(0, Answer::Version(0)));
    let err = start_with(&mut m, "start {}").unwrap_err();
    assert!(err.to_string().contains(NOT_STARTED), "{err}");
    assert_eq!(m.installs, 1);
    assert!(m.sent.is_empty());
}

#[test]
fn not_allowed_asks_install_once() {
    let raw = connected(0, Answer::NotAllowed);
    assert_eq!(
        next_step(classify(raw).0, classify(raw).1, false),
        Step::Install
    );
    let mut m = Fake::new(raw);
    assert!(start_with(&mut m, "start {}").is_err());
    assert_eq!(m.installs, 1);
    // After the install the service lets the user in: the request goes.
    m.raw = connected(0, Answer::Version(PROTO));
    start_with(&mut m, "start {}").unwrap();
    assert_eq!(m.sent, ["start {}"]);
}

#[test]
fn same_proto_sends_without_window() {
    let mut m = Fake::new(connected(0, Answer::Version(PROTO)));
    start_with(&mut m, "start {\"socks\":1}").unwrap();
    assert_eq!(m.installs, 0);
    assert_eq!(m.sent, ["start {\"socks\":1}"]);
}

#[test]
fn loaded_no_socket_waits() {
    let raw = missing(true, true);
    assert_eq!(classify(raw), (PipeOpen::Missing, ServiceState::Starting));
    let mut m = Fake::new(raw);
    assert!(start_with(&mut m, "start {}").is_err());
    assert_eq!(m.installs, 0);
}

#[test]
fn unit_not_loaded_installs() {
    let raw = missing(false, true);
    assert_eq!(classify(raw), (PipeOpen::Missing, ServiceState::Stopped));
    let mut m = Fake::new(raw);
    assert!(start_with(&mut m, "start {}").is_err());
    assert_eq!(m.installs, 1);
}

#[test]
fn nothing_installs() {
    let raw = missing(false, false);
    assert_eq!(classify(raw), (PipeOpen::Missing, ServiceState::Absent));
    let mut m = Fake::new(raw);
    assert!(start_with(&mut m, "start {}").is_err());
    assert_eq!(m.installs, 1);
}

#[test]
fn answer_lines_are_read() {
    let not_allowed = format!(
        "{{\"error\":\"{}\"}}",
        crate::tunnel::service::proto::NOT_ALLOWED
    );
    assert_eq!(answer_of(&not_allowed), Answer::NotAllowed);
    assert_eq!(answer_of("{\"state\":\"idle\"}"), Answer::Version(0));
    assert_eq!(
        answer_of("{\"state\":\"idle\",\"proto\":2}"),
        Answer::Version(2)
    );
    assert_eq!(answer_of("garbage"), Answer::None);
}

#[test]
fn quiet_root_peer_is_starting() {
    assert_eq!(
        classify(connected(0, Answer::None)),
        (PipeOpen::Open { server: PID }, ServiceState::Starting)
    );
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn ask_refuses_non_root_server() {
    use super::super::service_unix_sys::ask_at;
    use crate::tunnel::client::Cmd;
    use tokio::io::AsyncReadExt;
    // SAFETY: `geteuid` takes no arguments and cannot fail.
    if unsafe { libc::geteuid() } == 0 {
        return; // the test is its own server: it is root, nothing to refuse
    }
    let dir = std::env::temp_dir().join(format!("mt-ask-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("s.sock");
    let listener = tokio::net::UnixListener::bind(&path).unwrap();
    let server = crate::node::output::spawn(async move {
        let (mut conn, _) = listener.accept().await.unwrap();
        let mut got = Vec::new();
        conn.read_to_end(&mut got).await.unwrap();
        got
    });
    let err = ask_at(&path, Cmd::Status).await.unwrap_err();
    assert_eq!(err.to_string(), NOT_SERVICE);
    assert!(
        server.await.unwrap().is_empty(),
        "a line left for a server that is not root"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn refusal_before_proto() {
    let no_proto = format!(
        "{{\"error\":\"{}\"}}",
        crate::tunnel::service::proto::NOT_ALLOWED
    );
    let with_proto = format!(
        "{{\"error\":\"{}\",\"proto\":0}}",
        crate::tunnel::service::proto::NOT_ALLOWED
    );
    // The refusal has no `proto`; it must not read as version 0 ("old service").
    assert_eq!(answer_of(&no_proto), Answer::NotAllowed);
    assert_eq!(answer_of(&with_proto), Answer::NotAllowed);
    assert_eq!(
        classify(connected(0, Answer::NotAllowed)),
        (PipeOpen::Denied, ServiceState::Running(PID))
    );
}

#[test]
fn eacces_asks_install_once() {
    use std::io::ErrorKind;
    assert_eq!(super::refusal(ErrorKind::PermissionDenied), Peer::Denied);
    assert_eq!(super::refusal(ErrorKind::NotFound), Peer::Missing);
    assert_eq!(super::refusal(ErrorKind::ConnectionRefused), Peer::Missing);
    // Even with the daemon loaded, a socket that does not let the user in is replaced (one window), not waited for.
    let raw = Raw {
        peer: Peer::Denied,
        loaded: true,
        unit: true,
    };
    assert_eq!(classify(raw).0, PipeOpen::Denied);
    let mut m = Fake::new(raw);
    assert!(start_with(&mut m, "start {}").is_err());
    assert_eq!(m.installs, 1);
    assert!(m.sent.is_empty());
}

fn status_text(version: Option<&str>) -> String {
    match version {
        Some(v) => format!("{{\"state\":\"idle\",\"proto\":{PROTO},\"version\":\"{v}\"}}"),
        None => format!("{{\"state\":\"idle\",\"proto\":{PROTO}}}"),
    }
}

#[test]
fn same_version_is_used() {
    let answer = answer_of(&status_text(Some(env!("CARGO_PKG_VERSION"))));
    assert_eq!(answer, Answer::Version(PROTO));
    assert_eq!(
        classify(connected(0, answer)).0,
        PipeOpen::Open { server: PID }
    );
}

#[test]
fn other_version_is_replaced() {
    let answer = answer_of(&status_text(Some("0.0.1-other")));
    assert_eq!(answer, Answer::OtherBuild);
    assert_eq!(classify(connected(0, answer)).0, PipeOpen::Denied);
    let mut m = Fake::new(connected(0, answer));
    assert!(start_with(&mut m, "start {}").is_err());
    assert_eq!(m.installs, 1);
}

#[test]
fn answer_without_version_is_replaced() {
    let answer = answer_of(&status_text(None));
    assert_eq!(answer, Answer::OtherBuild);
    assert_eq!(classify(connected(0, answer)).0, PipeOpen::Denied);
}

#[test]
fn outdated_service_gets_update_prompt() {
    let root = |answer| Peer::Connected {
        pid: PID,
        euid: 0,
        answer,
    };
    assert!(outdated(root(answer_of(&status_text(Some("0.0.1-other"))))));
    assert!(outdated(root(answer_of(&status_text(None)))));
    assert!(outdated(root(Answer::Version(PROTO + 1))));
    let own = status_text(Some(env!("CARGO_PKG_VERSION")));
    assert!(!outdated(root(answer_of(&own))));
    assert!(!outdated(root(Answer::NotAllowed)));
    assert!(!outdated(root(Answer::None)));
    let other_user = Peer::Connected {
        pid: PID,
        euid: 1000,
        answer: Answer::OtherBuild,
    };
    assert!(!outdated(other_user));
    assert!(!outdated(Peer::Missing));
    assert!(!outdated(Peer::Denied));
}

/// Connects while the first `fails` tries end with `kind`; the result and the number of tries.
async fn connect_after(fails: u32, kind: ErrorKind) -> (io::Result<u32>, u32) {
    let mut tries = 0;
    let result = connect_patiently(|| {
        tries += 1;
        std::future::ready(match tries > fails {
            true => Ok(7),
            false => Err(io::Error::from(kind)),
        })
    })
    .await;
    (result, tries)
}

#[tokio::test(start_paused = true)]
async fn a_full_queue_is_tried_again_up_to_the_limit() {
    let full = ErrorKind::WouldBlock;
    let (result, tries) = connect_after(2, full).await;
    assert_eq!((result.unwrap(), tries), (7, 3));
    let (result, tries) = connect_after(BUSY_TRIES - 1, full).await;
    assert_eq!((result.unwrap(), tries), (7, BUSY_TRIES));
    let began = tokio::time::Instant::now();
    let (result, tries) = connect_after(u32::MAX, full).await;
    assert_eq!((result.unwrap_err().kind(), tries), (full, BUSY_TRIES));
    assert!(began.elapsed() < Duration::from_secs(1));
}

#[tokio::test(start_paused = true)]
async fn a_socket_that_is_absent_or_closed_to_the_user_is_tried_once() {
    for kind in [ErrorKind::NotFound, ErrorKind::PermissionDenied] {
        let (result, tries) = connect_after(u32::MAX, kind).await;
        assert_eq!((result.unwrap_err().kind(), tries), (kind, 1));
    }
    // macOS answers so also when the queue is full.
    let expected = if cfg!(target_os = "macos") { 3 } else { 1 };
    let (_, tries) = connect_after(2, ErrorKind::ConnectionRefused).await;
    assert_eq!(tries, expected);
}

/// The queue of the socket is full at the first try, and has room later: the client gets through.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_waits_out_a_full_queue() {
    use super::super::service_unix_sys::ask_at;
    use crate::tunnel::client::Cmd;
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixListener;

    let path = std::env::temp_dir().join(format!("mt-full-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).unwrap();
    // SAFETY: the descriptor is the open listening socket; a second `listen` only changes its queue.
    assert_eq!(unsafe { libc::listen(listener.as_raw_fd(), 1) }, 0);
    let mut waiting = Vec::new();
    while let Ok(stream) = tokio::net::UnixStream::connect(&path).await {
        waiting.push(stream);
    }
    let drain = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        (0..=waiting.len()).for_each(|_| drop(listener.accept()));
    });
    let answer = ask_at(&path, Cmd::Status).await;
    let _ = std::fs::remove_file(&path);
    // Connected: the test's own socket is not served by root, and only a connected client can tell.
    // SAFETY: `geteuid` has no arguments and cannot fail.
    let root = unsafe { libc::geteuid() } == 0;
    let why = format!("{:#}", answer.unwrap_err());
    assert!(root || why.contains(NOT_SERVICE), "{why}");
    assert!(!why.contains("not reachable"), "{why}");
    // The last, because it waits for this client: without one it has no end.
    drain.join().unwrap();
}

#[test]
fn an_open_folder_is_told_before_the_password_window() {
    let mut windows = 0;
    let mut window = |answer: Result<(), ElevateError>| {
        windows += 1;
        answer
    };
    let refused = install_checked(|| anyhow::bail!("the folder is open"), || window(Ok(())));
    assert!(
        matches!(&refused, Err(ElevateError::NotInstalled(why)) if why == "the folder is open"),
        "{refused:?}"
    );
    install_checked(|| Ok(()), || window(Ok(()))).unwrap();
    let failed = install_checked(|| Ok(()), || window(Err(ElevateError::Refused)));
    assert!(matches!(failed, Err(ElevateError::Refused)), "{failed:?}");
    assert_eq!(windows, 2);
}

#[test]
fn a_folder_that_this_user_cannot_read_is_left_to_root() {
    use anyhow::Context;

    let failed = |kind: ErrorKind| {
        let read: io::Result<()> = Err(kind.into());
        read.context("cannot check the folder")
    };
    let mut windows = 0;
    let mut window = || {
        windows += 1;
        Ok(())
    };
    install_checked(|| failed(ErrorKind::PermissionDenied), &mut window).unwrap();
    for kind in [ErrorKind::NotFound, ErrorKind::Other] {
        let refused = install_checked(|| failed(kind), &mut window);
        assert!(
            matches!(&refused, Err(ElevateError::NotInstalled(why)) if why.starts_with("cannot check the folder: ")),
            "{refused:?}"
        );
    }
    assert_eq!(windows, 1);
}
