//! The desktop window as a child process (`meshtown-window`, next to the tray binary).
//!
//! The tray talks to the window through the child's stdin, one line per request: `open <url>` goes to the
//! page and shows the window. The first line of a new window is always `open`. The end of stdin closes the
//! window. The window exits with code 0 when the user closes it and with code 3 when it cannot create the
//! web view. Code 3 and a failed start switch the window off until the tray exits: the caller opens the
//! browser instead. An exit in the first 300 ms after the start and the exit code 127 (the loader did not
//! find a library) switch the window off in the same way.

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The exit code of the window that could not create its web view.
const EXIT_NO_WEBVIEW: i32 = 3;

/// The exit code of a program that the loader could not start (a missing shared library).
const EXIT_NO_LOADER: i32 = 127;

/// How long a new window may take to show that it cannot start.
const START_GRACE: Duration = Duration::from_millis(300);

/// The time between two checks of a new window.
const START_POLL: Duration = Duration::from_millis(20);

/// The window process, as far as the tray needs it.
pub(super) trait WindowProc: Send {
    /// The exit code when the process has ended; `None` while it runs.
    fn try_wait(&mut self) -> io::Result<Option<i32>>;
    fn send_line(&mut self, line: &str) -> io::Result<()>;
    fn close_stdin(&mut self);
}

/// Starts window processes.
pub(super) trait WindowLauncher: Send + Sync {
    /// Starts a window and sends it `first_line`. `Ok(None)`: there is no window program.
    fn spawn(&self, first_line: &str) -> io::Result<Option<Box<dyn WindowProc>>>;
}

enum WindowHostState {
    /// No window yet, or the last one has exited.
    Idle,
    Running(Box<dyn WindowProc>),
    /// Not usable until the tray exits.
    Off,
}

pub(super) struct WindowHost {
    launcher: Box<dyn WindowLauncher>,
    state: Mutex<WindowHostState>,
    grace: Duration,
}

impl WindowHost {
    pub(super) fn new(launcher: Box<dyn WindowLauncher>) -> Self {
        Self::with_grace(launcher, START_GRACE)
    }

    pub(super) fn with_grace(launcher: Box<dyn WindowLauncher>, grace: Duration) -> Self {
        WindowHost {
            launcher,
            state: Mutex::new(WindowHostState::Idle),
            grace,
        }
    }

    /// Shows `url` in the window, starting it when needed. `false`: the caller opens the browser.
    pub(super) fn open(&self, url: &str) -> bool {
        if url.contains(['\n', '\r']) {
            return false;
        }
        let line = format!("open {url}");
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(*state, WindowHostState::Off) {
            return false;
        }
        if let WindowHostState::Running(proc) = &mut *state {
            match ask_live(proc.as_mut(), &line) {
                Live::Served => return true,
                Live::Broken => *state = WindowHostState::Off,
                Live::Gone => *state = WindowHostState::Idle,
            }
        }
        if matches!(*state, WindowHostState::Off) {
            return false;
        }
        *state = self.start(&line);
        matches!(*state, WindowHostState::Running(_))
    }

    fn start(&self, line: &str) -> WindowHostState {
        match self.launcher.spawn(line) {
            Ok(Some(mut proc)) => match wait_early_exit(proc.as_mut(), self.grace) {
                Some(code) => {
                    super::log_tray(&format!("window exited at start with code {code}"));
                    WindowHostState::Off
                }
                None => WindowHostState::Running(proc),
            },
            Ok(None) => WindowHostState::Off,
            Err(e) => {
                super::log_tray(&format!("window did not start: {e}"));
                WindowHostState::Off
            }
        }
    }

    /// Collects the exit code of a window that has ended, so the process does not stay a zombie.
    /// A window that cannot work here switches the host off; any other ended window leaves it idle.
    pub(super) fn reap(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let WindowHostState::Running(proc) = &mut *state else {
            return;
        };
        match proc.try_wait() {
            Ok(None) => {}
            Ok(Some(EXIT_NO_WEBVIEW | EXIT_NO_LOADER)) | Err(_) => *state = WindowHostState::Off,
            Ok(Some(_)) => *state = WindowHostState::Idle,
        }
    }

    /// The tray quits: closes the stdin of the window, which then closes itself.
    pub(super) fn close(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let WindowHostState::Running(proc) = &mut *state {
            proc.close_stdin();
        }
        *state = WindowHostState::Off;
    }
}

/// Waits up to `grace` for the new window to end. Returns its exit code when it ends.
fn wait_early_exit(proc: &mut dyn WindowProc, grace: Duration) -> Option<i32> {
    let deadline = Instant::now() + grace;
    loop {
        if let Ok(Some(code)) = proc.try_wait() {
            return Some(code);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        std::thread::sleep(left.min(START_POLL));
    }
}

enum Live {
    Served,
    /// The window ended and a new one may start.
    Gone,
    /// The window cannot work here.
    Broken,
}

fn ask_live(proc: &mut dyn WindowProc, line: &str) -> Live {
    match proc.try_wait() {
        Ok(None) if proc.send_line(line).is_ok() => Live::Served,
        Ok(None) => {
            proc.close_stdin();
            Live::Gone
        }
        Ok(Some(EXIT_NO_WEBVIEW | EXIT_NO_LOADER)) | Err(_) => Live::Broken,
        Ok(Some(_)) => Live::Gone,
    }
}

static HOST: OnceLock<WindowHost> = OnceLock::new();

fn host() -> &'static WindowHost {
    HOST.get_or_init(|| WindowHost::new(Box::new(ProgramLauncher)))
}

/// Shows `url` in the desktop window. `false`: open the browser instead.
pub(super) fn open_in_window(url: &str) -> bool {
    host().open(url)
}

/// Collects an ended window; the tray calls it on every poll tick.
pub(super) fn reap_window() {
    if let Some(host) = HOST.get() {
        host.reap();
    }
}

/// Closes the window when the tray quits.
pub(super) fn close_window() {
    if let Some(host) = HOST.get() {
        host.close();
    }
}

/// The window program next to the tray binary.
struct ProgramLauncher;

fn window_program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let name = format!("meshtown-window{}", std::env::consts::EXE_SUFFIX);
    let path = exe.parent()?.join(name);
    path.is_file().then_some(path)
}

impl WindowLauncher for ProgramLauncher {
    fn spawn(&self, first_line: &str) -> io::Result<Option<Box<dyn WindowProc>>> {
        let Some(program) = window_program() else {
            return Ok(None);
        };
        let mut child = Command::new(program)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()?;
        let stdin = child.stdin.take();
        let mut proc = ChildProc { child, stdin };
        proc.send_line(first_line)?;
        Ok(Some(Box::new(proc)))
    }
}

struct ChildProc {
    child: Child,
    stdin: Option<ChildStdin>,
}

impl WindowProc for ChildProc {
    fn try_wait(&mut self) -> io::Result<Option<i32>> {
        Ok(self.child.try_wait()?.map(|s| s.code().unwrap_or(-1)))
    }

    fn send_line(&mut self, line: &str) -> io::Result<()> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))?;
        writeln!(stdin, "{line}")?;
        stdin.flush()
    }

    fn close_stdin(&mut self) {
        self.stdin = None;
    }
}

#[cfg(test)]
#[path = "window_child_tests.rs"]
mod tests;
