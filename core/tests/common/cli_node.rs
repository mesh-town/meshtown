//! A real `meshtown` process for command line tests: `CliNode` runs the node on its own settings file in a
//! temporary directory with a page port chosen by the system, and `cli`/`cli_in` run client commands against it.
//! Each scenario uses only part of this module: `#![allow(dead_code)]` below is about the functions kept for a
//! neighbouring file. The process never sees the environment of the person running the tests: no key, invite or
//! settings path variable, and the home directories point at the temporary directory.
#![allow(dead_code)]

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use meshtown_core::members::network_key::{managed_key_with_label, NetworkKey};
use meshtown_core::transport::net::NodeSecret;

/// How long `CliNode::start` waits for the page address line.
const START_LIMIT: Duration = Duration::from_secs(30);

/// A running node; the process is killed and the directory removed on drop.
pub struct CliNode {
    pub child: Child,
    pub dir: PathBuf,
    pub port: u16,
    lines: Receiver<String>,
    /// Every line read so far, both streams.
    pub seen: Vec<String>,
}

impl CliNode {
    /// Starts `run --config <dir>/config.json --web-port 0 --set checks.enabled=false --no-socks` plus `extra`; returns once the
    /// page address is printed.
    pub fn start(extra: &[&str]) -> CliNode {
        CliNode::start_in(scratch_dir("node"), extra)
    }

    /// The same, with `config_json` written as the settings file first.
    pub fn start_with_config(config_json: &str, extra: &[&str]) -> CliNode {
        let dir = scratch_dir("node");
        std::fs::write(dir.join("config.json"), config_json).expect("settings file");
        CliNode::start_in(dir, extra)
    }

    pub fn start_in(dir: PathBuf, extra: &[&str]) -> CliNode {
        let config = dir.join("config.json");
        let mut node = CliNode::spawn(
            dir,
            &[
                &["run", "--config", config.to_str().expect("utf-8 path")],
                &["--web-port", "0", "--set", "checks.enabled=false"][..],
                &["--no-socks"],
                extra,
            ]
            .concat(),
        );
        let line = node
            .wait_line("?token=", START_LIMIT)
            .expect("the page address was not printed");
        node.port = page_port(&line);
        node
    }

    /// Runs `meshtown <args>` in the isolated environment with both output streams collected; does not wait for
    /// any line. The directory is removed on drop.
    pub fn spawn(dir: PathBuf, args: &[&str]) -> CliNode {
        CliNode::spawn_with(dir, args, |_| {})
    }

    /// The same, with `setup` applied to the command before it starts (for example a `pre_exec` hook).
    pub fn spawn_with(dir: PathBuf, args: &[&str], setup: impl FnOnce(&mut Command)) -> CliNode {
        let mut command = isolated(Command::new(env!("CARGO_BIN_EXE_meshtown")), &dir);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        setup(&mut command);
        let mut child = command.spawn().expect("start meshtown");
        let (tx, rx) = channel();
        pump(child.stdout.take().unwrap(), tx.clone());
        pump(child.stderr.take().unwrap(), tx);
        CliNode {
            child,
            dir,
            port: 0,
            lines: rx,
            seen: Vec::new(),
        }
    }

    /// Sends SIGTERM to the process (unix only; there is no `libc` call here, the `kill` tool does it).
    pub fn sigterm(&self) {
        let status = Command::new("kill")
            .args(["-TERM", &self.child.id().to_string()])
            .status()
            .expect("start kill");
        assert!(status.success(), "kill -TERM failed: {status:?}");
    }

    /// Whether a line with `needle` has been read already.
    pub fn has_line(&self, needle: &str) -> bool {
        self.seen.iter().any(|l| l.contains(needle))
    }

    /// Reads the rest of what the process managed to print.
    pub fn drain(&mut self) {
        std::thread::sleep(Duration::from_millis(200));
        while let Ok(line) = self.lines.try_recv() {
            self.seen.push(line);
        }
    }

    /// Waits for a line with `needle`; the lines read are accumulated in `seen`.
    pub fn wait_line(&mut self, needle: &str, limit: Duration) -> Option<String> {
        if let Some(old) = self.seen.iter().find(|l| l.contains(needle)) {
            return Some(old.clone());
        }
        let deadline = Instant::now() + limit;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) => {
                    self.seen.push(line.clone());
                    if line.contains(needle) {
                        return Some(line);
                    }
                }
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    /// How many lines with `needle` the node has printed once it has been quiet for `settle`.
    pub fn count_lines(&mut self, needle: &str, settle: Duration) -> usize {
        let _ = self.wait_line("\u{0}never", settle);
        self.seen.iter().filter(|l| l.contains(needle)).count()
    }

    /// Waits for the process to exit; `None` if it is still running after `limit`.
    pub fn wait_exit(&mut self, limit: Duration) -> Option<ExitStatus> {
        let deadline = Instant::now() + limit;
        loop {
            if let Some(status) = self.child.try_wait().expect("wait") {
                return Some(status);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The permanent token the node wrote beside the settings file.
    pub fn token(&self) -> String {
        std::fs::read_to_string(self.dir.join("web-token"))
            .expect("web-token")
            .trim()
            .to_string()
    }

    /// Runs a client command against this node: `--config` and `--web-port` are appended.
    pub fn cli(&self, args: &[&str]) -> Output {
        cli_in(args, &self.dir, self.port)
    }
}

impl Drop for CliNode {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Runs a client command with `--config <dir>/config.json --web-port <port>` appended.
pub fn cli_in(args: &[&str], dir: &Path, port: u16) -> Output {
    isolated(Command::new(env!("CARGO_BIN_EXE_meshtown")), dir)
        .args(args)
        .arg("--config")
        .arg(dir.join("config.json"))
        .args(["--web-port", &port.to_string()])
        .output()
        .expect("start meshtown")
}

/// Takes the environment of the person running the tests away from the process.
fn isolated(command: Command, dir: &Path) -> Command {
    let mut command = command;
    command
        .env("TOWNJUMP_BOOTSTRAP", "127.0.0.1:9")
        .env_remove("MESHTOWN_KEY")
        .env_remove("MESHTOWN_INVITE")
        .env_remove("MESHTOWN_CONFIG")
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir)
        .env("APPDATA", dir);
    command
}

/// A fresh empty directory in the system temporary directory. Tests of one binary run in parallel threads of the
/// same process and the clock may repeat a reading, so a counter keeps the names apart.
pub fn scratch_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("mesh-cli-{tag}-{}-{nanos}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temporary directory");
    dir
}

/// A port nobody is listening on right now.
pub fn free_port() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    l.local_addr().unwrap().port()
}

/// The standard output of a finished command as text.
pub fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// The standard error of a finished command as text.
pub fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn pump(stream: impl std::io::Read + Send + 'static, tx: Sender<String>) {
    std::thread::spawn(move || {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
}

/// The port from the page address line.
fn page_port(line: &str) -> u16 {
    let url = line.split("http://").nth(1).expect("address in the line");
    let rest = url
        .strip_prefix("127.0.0.1:")
        .expect("address on 127.0.0.1");
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().expect("port")
}

/// Runs the program with no arguments and the isolated environment, in `dir`.
pub fn cli_no_args(dir: &Path) -> Output {
    isolated(Command::new(env!("CARGO_BIN_EXE_meshtown")), dir)
        .current_dir(dir)
        .output()
        .expect("start meshtown")
}

/// Starts a client command without waiting for it: `--config <dir>/config.json --web-port <port>` are appended and
/// both output streams are piped. The caller kills it.
pub fn spawn_cli(args: &[&str], dir: &Path, port: u16) -> Child {
    isolated(Command::new(env!("CARGO_BIN_EXE_meshtown")), dir)
        .args(args)
        .arg("--config")
        .arg(dir.join("config.json"))
        .args(["--web-port", &port.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start meshtown")
}

/// A Managed network key of a fresh base, created by an arbitrary node.
pub fn managed_key_text() -> String {
    let root = NodeSecret::from_bytes(&[31; 32]).peer_id();
    let base = NetworkKey::generate().unwrap().to_bytes();
    managed_key_with_label(None, &base, &root)
}

/// A scratch directory the owner alone may enter (the settings file refuses a looser one).
pub fn private_dir(tag: &str) -> PathBuf {
    let dir = scratch_dir(tag);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).expect("mode");
    }
    dir
}
