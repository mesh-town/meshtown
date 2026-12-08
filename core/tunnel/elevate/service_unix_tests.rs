use std::time::Duration;

use super::super::command::ElevateError;
use super::super::service::{
    next_step, start_with, Machine, PipeOpen, ServiceState, Step, NOT_SERVICE, NOT_STARTED,
    WAIT_STEP,
};
use super::{answer_of, classify, outdated, Answer, Peer, Raw};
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
