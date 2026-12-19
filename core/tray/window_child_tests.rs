//! Tests of the window host with a fake window process.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;

#[derive(Default)]
struct FakeProcState {
    spawns: usize,
    lines: Vec<String>,
    stdin_closed: bool,
    exit: Option<i32>,
    /// The exit code that a new process shows at once.
    exit_at_start: Option<i32>,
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

fn host(has_program: bool, fails: bool) -> (WindowHost, Arc<Mutex<FakeProcState>>) {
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
