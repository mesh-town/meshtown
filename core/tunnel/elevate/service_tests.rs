use std::path::PathBuf;

use super::command::ElevateError;
use std::time::Duration;

use super::service::{
    answer_result, install_check, next_step, open_patiently, refusal, request_for, start_with,
    Machine, PipeOpen, ServiceStart, ServiceState, Step, BUSY_PAUSE, BUSY_TRIES,
    OUTSIDE_PROGRAM_FILES, WAIT_STEP,
};
use super::system::Elevate;
use crate::tunnel::args::{HelperArgs, RunSpec};

const PID: u32 = 4242;

#[test]
fn service_start_cannot_restore() {
    assert!(!ServiceStart.restores());
}

#[test]
fn next_step_table() {
    use PipeOpen::{Busy, Denied, Missing, Open};
    use ServiceState::{Absent, Running, Starting, Stopped};
    let own = Open { server: PID };
    let table = [
        (own, Running(PID), false, Step::Send),
        // A server that is not the service: the request does not leave.
        (Open { server: 7 }, Running(PID), false, Step::Fail),
        (own, Stopped, false, Step::Fail),
        (own, Absent, false, Step::Fail),
        (own, Starting, false, Step::Wait),
        (Open { server: 0 }, Running(0), false, Step::Fail),
        (Missing, Running(PID), false, Step::Wait),
        (Missing, Starting, false, Step::Wait),
        (Busy, Running(PID), false, Step::Wait),
        (Busy, Starting, true, Step::Wait),
        (Missing, Absent, false, Step::Install),
        (Missing, Stopped, false, Step::Install),
        (Missing, Absent, true, Step::Wait),
        (Missing, Stopped, true, Step::Wait),
        (Denied, Running(PID), false, Step::Install),
        (Denied, Absent, false, Step::Install),
        (Denied, Running(PID), true, Step::Wait),
        (Denied, Absent, true, Step::Wait),
    ];
    for (pipe, service, installed, want) in table {
        assert_eq!(
            next_step(pipe, service, installed),
            want,
            "{pipe:?} {service:?} {installed}"
        );
    }
}

fn run_args(apps: Option<PathBuf>) -> HelperArgs {
    HelperArgs::run(RunSpec {
        socks: 1080,
        parent: 1,
        state: PathBuf::from("state"),
        control: 2,
        token_file: PathBuf::from("token"),
        apps,
        hold: false,
    })
}

fn held_args() -> HelperArgs {
    HelperArgs::run(RunSpec {
        socks: 1080,
        parent: 1,
        state: PathBuf::from("state"),
        control: 2,
        token_file: PathBuf::from("token"),
        apps: None,
        hold: true,
    })
}

#[test]
fn request_carries_hold_only_when_strict() {
    let held = request_for(&held_args()).unwrap();
    assert!(held.contains(r#""hold":true"#), "{held}");
    let plain = request_for(&run_args(None)).unwrap();
    assert!(!plain.contains("hold"), "{plain}");
    assert!(
        !held_args().argv().contains(&"--hold".to_string()),
        "the helper takes no hold flag"
    );
}

#[test]
fn start_line_carries_apps() {
    let dir = std::env::temp_dir().join(format!("meshtown-service-apps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("tunnel.apps");
    std::fs::write(&file, "a.exe\nb.exe\n\n").unwrap();
    let line = request_for(&run_args(Some(file))).unwrap();
    assert!(line.starts_with("start "), "{line}");
    assert!(line.contains(r#""apps":["a.exe","b.exe"]"#), "{line}");
    assert!(line.contains(r#""socks":1080"#), "{line}");
    let none = request_for(&run_args(Some(dir.join("missing")))).unwrap();
    assert!(none.contains(r#""apps":[]"#), "{none}");
    let unset = request_for(&run_args(None)).unwrap();
    assert!(unset.contains(r#""apps":[]"#), "{unset}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn restore_is_refused_without_prompt() {
    let args = HelperArgs::restore(PathBuf::from("state"));
    assert!(matches!(request_for(&args), Err(ElevateError::Os(_))));
    let Err(ElevateError::Os(e)) = ServiceStart.spawn_helper(&args) else {
        panic!("a restore must be refused");
    };
    assert_eq!(e.to_string(), "the service has nothing to restore");
}

type Look = (PipeOpen, ServiceState);

/// The system on virtual clocks: `look` answers by the time and the number of the call, `pause` is one step.
struct Fake {
    clock: Duration,
    looks: usize,
    installs: usize,
    sent: Vec<String>,
    look: Box<dyn FnMut(Duration, usize) -> Look>,
    install: fn() -> Result<(), ElevateError>,
}

impl Fake {
    fn new(look: impl FnMut(Duration, usize) -> Look + 'static) -> Self {
        Self {
            clock: Duration::ZERO,
            looks: 0,
            installs: 0,
            sent: Vec::new(),
            look: Box::new(look),
            install: || Ok(()),
        }
    }
}

impl Machine for Fake {
    fn look(&mut self) -> Look {
        self.looks += 1;
        (self.look)(self.clock, self.looks)
    }

    fn send(&mut self, line: &str) -> Result<(), ElevateError> {
        self.sent.push(line.to_string());
        Ok(())
    }

    fn install(&mut self) -> Result<(), ElevateError> {
        self.installs += 1;
        (self.install)()
    }

    fn elapsed(&self) -> Duration {
        self.clock
    }

    fn pause(&mut self) {
        self.clock += WAIT_STEP;
    }
}

fn os_text(result: Result<(), ElevateError>) -> String {
    match result {
        Err(ElevateError::Os(e)) => e.to_string(),
        other => panic!("expected an OS error, got {other:?}"),
    }
}

#[test]
fn install_is_asked_once() {
    let mut m = Fake::new(|clock, _| match clock < Duration::from_secs(10) {
        true => (PipeOpen::Missing, ServiceState::Running(PID)),
        false => (PipeOpen::Missing, ServiceState::Absent),
    });
    let result = start_with(&mut m, "start {}");
    assert_eq!(os_text(result), "the virtual network service did not start");
    assert_eq!(m.installs, 1);
    assert!(m.sent.is_empty());
    let end = m.clock;
    assert!(
        end >= Duration::from_secs(30) && end <= Duration::from_millis(30_500),
        "{end:?}"
    );
}

#[test]
fn refused_install_ends_the_start() {
    let mut m = Fake::new(|_, _| (PipeOpen::Missing, ServiceState::Absent));
    m.install = || Err(ElevateError::Refused);
    assert!(matches!(
        start_with(&mut m, "start {}"),
        Err(ElevateError::Refused)
    ));
    assert_eq!((m.installs, m.looks), (1, 1));
}

const PROGRAM_FILES: &str = r"C:\Program Files";
const DOWNLOADS_EXE: &str = r"D:\Downloads\meshtown-0.3.706\meshtown.exe";

#[test]
fn install_check_lets_in_a_program_in_program_files() {
    let exe = r"C:\Program Files\Mesh Town\meshtown.exe";
    assert!(install_check(exe, PROGRAM_FILES).is_ok());
}

#[test]
fn install_check_refuses_a_program_outside_program_files() {
    for exe in [DOWNLOADS_EXE, r"C:\Program Files Evil\meshtown.exe"] {
        let text = os_text(install_check(exe, PROGRAM_FILES));
        assert_eq!(text, OUTSIDE_PROGRAM_FILES, "{exe}");
    }
}

#[test]
fn program_outside_program_files_ends_the_start_at_once() {
    let mut m = Fake::new(|_, _| (PipeOpen::Missing, ServiceState::Absent));
    m.install = || install_check(DOWNLOADS_EXE, PROGRAM_FILES);
    let result = start_with(&mut m, "start {}");
    assert_eq!(os_text(result), OUTSIDE_PROGRAM_FILES);
    assert_eq!((m.installs, m.looks, m.clock), (1, 1, Duration::ZERO));
}

#[test]
fn foreign_server_gets_nothing() {
    let mut m = Fake::new(|_, _| (PipeOpen::Open { server: 7 }, ServiceState::Running(PID)));
    let result = start_with(&mut m, "start {}");
    assert_eq!(
        os_text(result),
        "the pipe is not served by the tunnel service"
    );
    assert_eq!((m.sent.len(), m.installs), (0, 0));
}

#[test]
fn started_service_gets_the_line() {
    let own = PipeOpen::Open { server: PID };
    let mut queue = vec![
        (PipeOpen::Missing, ServiceState::Absent),
        (PipeOpen::Missing, ServiceState::Starting),
        (PipeOpen::Missing, ServiceState::Starting),
        (own, ServiceState::Starting),
        (own, ServiceState::Running(PID)),
    ]
    .into_iter();
    let mut m = Fake::new(move |_, _| queue.next().expect("no look after the send"));
    start_with(&mut m, "start {\"socks\":1080}").unwrap();
    assert_eq!(m.installs, 1);
    assert_eq!(m.sent, vec!["start {\"socks\":1080}".to_string()]);
}

#[test]
fn pipe_errors_are_read() {
    assert_eq!(refusal(Some(5)), PipeOpen::Denied);
    assert_eq!(refusal(Some(231)), PipeOpen::Busy);
    assert_eq!(refusal(Some(2)), PipeOpen::Missing);
    assert_eq!(refusal(None), PipeOpen::Missing);
}

#[test]
fn error_answer_fails_the_start() {
    let text = os_text(answer_result(r#"{"error":"another tunnel is already on"}"#));
    assert!(text.contains("another tunnel is already on"), "{text}");
    assert!(answer_result(r#"{"state":"starting","iface":""}"#).is_ok());
}

async fn count_opens(answers: Vec<PipeOpen>) -> (PipeOpen, u32, Duration) {
    let began = tokio::time::Instant::now();
    let mut calls = 0u32;
    let (got, _) = open_patiently(|| {
        let at = (calls as usize).min(answers.len() - 1);
        calls += 1;
        (answers[at], None::<()>)
    })
    .await;
    (got, calls, began.elapsed())
}

#[tokio::test(start_paused = true)]
async fn busy_pipe_is_opened_again() {
    let own = PipeOpen::Open { server: 7 };
    let (got, calls, took) = count_opens(vec![PipeOpen::Busy, PipeOpen::Busy, own]).await;
    assert_eq!(got, own);
    assert_eq!(calls, 3);
    assert!(took >= BUSY_PAUSE * 2);
}

#[tokio::test(start_paused = true)]
async fn busy_pipe_gives_up_after_the_tries() {
    let (got, calls, _) = count_opens(vec![PipeOpen::Busy]).await;
    assert_eq!(got, PipeOpen::Busy);
    assert_eq!(calls, BUSY_TRIES);
}

#[tokio::test(start_paused = true)]
async fn denied_and_missing_are_not_repeated() {
    for answer in [PipeOpen::Denied, PipeOpen::Missing] {
        let (got, calls, _) = count_opens(vec![answer]).await;
        assert_eq!((got, calls), (answer, 1));
    }
}

#[tokio::test(start_paused = true)]
async fn open_pipe_is_not_repeated() {
    let own = PipeOpen::Open { server: 7 };
    let (got, calls, took) = count_opens(vec![own]).await;
    assert_eq!((got, calls), (own, 1));
    assert_eq!(took, Duration::ZERO);
}
