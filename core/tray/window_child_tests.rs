//! Tests of the window host with a fake window process.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;

#[derive(Default)]
pub(in crate::tray) struct FakeProcState {
    pub(in crate::tray) spawns: usize,
    pub(in crate::tray) lines: Vec<String>,
    stdin_closed: bool,
    pub(in crate::tray) exit: Option<i32>,
    /// The exit code that a new process shows at once.
    pub(in crate::tray) exit_at_start: Option<i32>,
}

struct FakeProc(Arc<Mutex<FakeProcState>>);

impl WindowProc for FakeProc {
    fn try_wait(&mut self) -> io::Result<Option<i32>> {
        Ok(self.0.lock().unwrap().exit)
    }
    fn send_line(&mut self, line: &str) -> io::Result<()> {
        self.0.lock().unwrap().lines.push(line.to_string());
        Ok(())
    }
    fn close_stdin(&mut self) {
        self.0.lock().unwrap().stdin_closed = true;
    }
}

struct FakeLauncher {
    shared: Arc<Mutex<FakeProcState>>,
    has_program: bool,
    fails: bool,
}

impl WindowLauncher for FakeLauncher {
    fn spawn(&self, first_line: &str) -> io::Result<Option<Box<dyn WindowProc>>> {
        let mut shared = self.shared.lock().unwrap();
        shared.spawns += 1;
        if !self.has_program {
            return Ok(None);
        }
        if self.fails {
            return Err(io::Error::other("no permission"));
        }
        shared.lines.push(first_line.to_string());
        shared.exit = shared.exit_at_start;
        drop(shared);
        Ok(Some(Box::new(FakeProc(self.shared.clone()))))
    }
}

pub(in crate::tray) fn host(
    has_program: bool,
    fails: bool,
) -> (WindowHost, Arc<Mutex<FakeProcState>>) {
    let shared: Arc<Mutex<FakeProcState>> = Arc::default();
    let launcher = FakeLauncher {
        shared: shared.clone(),
        has_program,
        fails,
    };
    (
        WindowHost::with_grace(Box::new(launcher), Duration::ZERO),
        shared,
    )
}

#[test]
fn no_window_binary_opens_browser() {
    let (host, shared) = host(false, false);
    assert!(!host.open("http://127.0.0.1:1/"));
    assert!(!host.open("http://127.0.0.1:1/"));
    assert_eq!(shared.lock().unwrap().spawns, 1);
}

#[test]
fn live_child_gets_open_line() {
    let (host, shared) = host(true, false);
    assert!(host.open("http://127.0.0.1:1/a"));
    assert!(host.open("http://127.0.0.1:1/b"));
    let s = shared.lock().unwrap();
    assert_eq!(s.spawns, 1);
    assert_eq!(
        s.lines,
        ["open http://127.0.0.1:1/a", "open http://127.0.0.1:1/b"]
    );
}

#[test]
fn exit_code_3_falls_back_to_browser_once() {
    let (host, shared) = host(true, false);
    assert!(host.open("http://127.0.0.1:1/"));
    shared.lock().unwrap().exit = Some(3);
    assert!(!host.open("http://127.0.0.1:1/"));
    assert!(!host.open("http://127.0.0.1:1/"));
    assert_eq!(shared.lock().unwrap().spawns, 1);
}

#[test]
fn closed_window_starts_a_new_one() {
    let (host, shared) = host(true, false);
    assert!(host.open("http://127.0.0.1:1/"));
    shared.lock().unwrap().exit = Some(0);
    assert!(host.open("http://127.0.0.1:1/"));
    assert_eq!(shared.lock().unwrap().spawns, 2);
}

#[test]
fn spawn_error_falls_back_to_browser() {
    let (host, shared) = host(true, true);
    assert!(!host.open("http://127.0.0.1:1/"));
    assert!(!host.open("http://127.0.0.1:1/"));
    assert_eq!(shared.lock().unwrap().spawns, 1);
}

#[test]
fn quit_closes_child_stdin() {
    let (host, shared) = host(true, false);
    assert!(host.open("http://127.0.0.1:1/"));
    host.close();
    assert!(shared.lock().unwrap().stdin_closed);
}

#[test]
fn early_exit_opens_browser_now() {
    let (host, shared) = host(true, false);
    shared.lock().unwrap().exit_at_start = Some(127);
    assert!(!host.open("http://127.0.0.1:1/"));
    assert!(matches!(*host.state.lock().unwrap(), WindowHostState::Off));
}

#[test]
fn early_exit_switches_window_off() {
    let (host, shared) = host(true, false);
    shared.lock().unwrap().exit_at_start = Some(127);
    assert!(!host.open("http://127.0.0.1:1/"));
    assert!(!host.open("http://127.0.0.1:1/"));
    assert_eq!(shared.lock().unwrap().spawns, 1);
}

#[test]
fn exit_code_127_after_start_is_broken() {
    let (host, shared) = host(true, false);
    assert!(host.open("http://127.0.0.1:1/"));
    shared.lock().unwrap().exit = Some(127);
    assert!(!host.open("http://127.0.0.1:1/"));
    assert!(!host.open("http://127.0.0.1:1/"));
    assert_eq!(shared.lock().unwrap().spawns, 1);
}

#[test]
fn reap_marks_ended_window_off() {
    let (host, shared) = host(true, false);
    assert!(host.open("http://127.0.0.1:1/"));
    shared.lock().unwrap().exit = Some(0);
    host.reap();
    assert!(matches!(*host.state.lock().unwrap(), WindowHostState::Idle));
    assert!(host.open("http://127.0.0.1:1/"));
    assert_eq!(shared.lock().unwrap().spawns, 2);
}

#[test]
fn reap_switches_broken_window_off() {
    let (host, shared) = host(true, false);
    assert!(host.open("http://127.0.0.1:1/"));
    shared.lock().unwrap().exit = Some(3);
    host.reap();
    assert!(matches!(*host.state.lock().unwrap(), WindowHostState::Off));
}

#[test]
fn reap_keeps_live_window() {
    let (host, shared) = host(true, false);
    assert!(host.open("http://127.0.0.1:1/a"));
    host.reap();
    assert!(matches!(
        *host.state.lock().unwrap(),
        WindowHostState::Running(_)
    ));
    assert!(host.open("http://127.0.0.1:1/b"));
    assert_eq!(shared.lock().unwrap().spawns, 1);
}

#[test]
fn load_goes_to_a_live_window() {
    let (host, shared) = host(true, false);
    assert!(host.open("http://127.0.0.1:1/a"));
    host.load("http://127.0.0.1:1/b");
    assert_eq!(
        shared.lock().unwrap().lines,
        ["open http://127.0.0.1:1/a", "load http://127.0.0.1:1/b"]
    );
}

#[test]
fn load_starts_no_window() {
    let (host, shared) = host(true, false);
    host.load("http://127.0.0.1:1/a");
    assert_eq!(shared.lock().unwrap().spawns, 0);
    assert!(host.open("http://127.0.0.1:1/b"));
    shared.lock().unwrap().exit = Some(0);
    host.load("http://127.0.0.1:1/c");
    let s = shared.lock().unwrap();
    assert_eq!(s.spawns, 1);
    assert_eq!(s.lines, ["open http://127.0.0.1:1/b"]);
}

#[test]
fn a_line_break_in_the_address_is_not_sent() {
    let (host, shared) = host(true, false);
    assert!(host.open("http://127.0.0.1:1/a"));
    host.load("http://127.0.0.1:1/b\nopen http://127.0.0.1:1/c");
    host.load("http://127.0.0.1:1/b\r");
    assert_eq!(shared.lock().unwrap().lines, ["open http://127.0.0.1:1/a"]);
}

#[test]
fn requests_are_read_until_the_end() {
    let output: &[u8] = b"signin\n\xff\nsignin #peers\nlast";
    let mut seen = Vec::new();
    program::read_requests(output, |line| seen.push(line.to_string()));
    assert_eq!(seen, ["signin", "\u{fffd}", "signin #peers", "last"]);
}

/// The launcher of the tray gives the lines of the window to the sign-in.
#[test]
fn the_real_launcher_serves_sign_in_requests() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    crate::tray::window_sign_in::set_page_url(|| {
        ASKED.fetch_add(1, Ordering::SeqCst);
        None
    });
    (program::ProgramLauncher::new().on_line)("signin");
    assert_eq!(ASKED.load(Ordering::SeqCst), 1);
}

/// `cat` stands in for the window: it writes each input line to its output.
#[cfg(unix)]
#[test]
fn the_output_of_the_window_is_read() {
    use std::time::Instant;
    static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let launcher = program::ProgramLauncher {
        program: || Some("/bin/cat".into()),
        on_line: |line| SEEN.lock().unwrap().push(line.to_string()),
    };
    let mut window = launcher
        .spawn("signin #peers")
        .expect("cat starts")
        .expect("a process");
    let deadline = Instant::now() + Duration::from_secs(10);
    while SEEN.lock().unwrap().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(*SEEN.lock().unwrap(), ["signin #peers"]);
    window.close_stdin();
    while window.try_wait().expect("state").is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn proven_goes_only_to_a_live_window() {
    let (host, shared) = host(true, false);
    host.proven();
    assert_eq!(shared.lock().unwrap().spawns, 0, "no new window");
    assert!(host.open("http://127.0.0.1:1/"));
    host.proven();
    shared.lock().unwrap().exit = Some(0);
    host.proven();
    let lines = shared.lock().unwrap().lines.clone();
    assert_eq!(lines, ["open http://127.0.0.1:1/", "proven"]);
}

#[test]
fn no_address_means_the_node_is_not_proven() {
    let (live, shared) = host(true, false);
    assert_eq!(live.open_with(|| None), None);
    assert_eq!(shared.lock().unwrap().spawns, 0);
    let url = || Some("http://127.0.0.1:1/".to_string());
    assert_eq!(live.open_with(url), Some(true));
    live.close();
    assert_eq!(live.open_with(|| panic!("no link when off")), Some(false));
}
