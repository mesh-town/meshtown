//! The real window process: the program next to the tray binary, with its stdin and stdout as channels.
//! A child module of `window_child`.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};

use super::{WindowLauncher, WindowProc};

/// Starts the window program and gives each line of its output to `on_line`.
pub(super) struct ProgramLauncher {
    pub(super) program: fn() -> Option<PathBuf>,
    pub(super) on_line: fn(&str),
}

impl ProgramLauncher {
    pub(super) fn new() -> Self {
        ProgramLauncher {
            program: window_program,
            on_line: crate::tray::window_sign_in::on_line,
        }
    }
}

/// The window program next to the tray binary.
fn window_program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let name = format!("meshtown-window{}", std::env::consts::EXE_SUFFIX);
    let path = exe.parent()?.join(name);
    path.is_file().then_some(path)
}

impl WindowLauncher for ProgramLauncher {
    fn spawn(&self, first_line: &str) -> io::Result<Option<Box<dyn WindowProc>>> {
        let Some(program) = (self.program)() else {
            return Ok(None);
        };
        let mut child = Command::new(program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        listen(&mut child, self.on_line);
        let stdin = child.stdin.take();
        let mut proc = ChildProc { child, stdin };
        proc.send_line(first_line)?;
        Ok(Some(Box::new(proc)))
    }
}

/// Reads the output of the window on its own thread until the output ends.
fn listen(child: &mut Child, on_line: fn(&str)) {
    if let Some(output) = child.stdout.take() {
        std::thread::spawn(move || read_requests(output, on_line));
    }
}

/// Gives each line to `each`. A line that is not UTF-8 does not end the reading.
pub(super) fn read_requests(output: impl Read, mut each: impl FnMut(&str)) {
    for line in BufReader::new(output).split(b'\n') {
        let Ok(line) = line else { break };
        each(&String::from_utf8_lossy(&line));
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
