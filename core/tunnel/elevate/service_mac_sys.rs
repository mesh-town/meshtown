//! The system calls of `service_mac`: the socket, the peer's credentials, `launchctl`, the install window.

#![cfg(target_os = "macos")]

use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::Context;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

use super::command::ElevateError;
use super::service::{
    answer_result, os, start_with, Machine, PipeOpen, ServiceState, NOT_SERVICE, WAIT_STEP,
};
use super::service_mac::{answer_of, classify, refusal, Answer, Peer, Raw};
use crate::tunnel::client::{parse_reply, Cmd, Reply};
use crate::tunnel::service::proto::{LABEL, MAX_REQUEST, PLIST, SOCKET};

/// How long one exchange may take; `stop` waits for the tunnel to be taken down.
const EXCHANGE: Duration = Duration::from_secs(5);
const EXCHANGE_STOP: Duration = Duration::from_secs(12);

/// One exchange over a connected socket: the request line, the answer line.
async fn talk(stream: UnixStream, line: &str, limit: Duration) -> anyhow::Result<String> {
    let exchange = async {
        let mut stream = stream;
        stream.write_all(format!("{line}\n").as_bytes()).await?;
        let mut answer = String::new();
        let mut reader = BufReader::new(stream.take(MAX_REQUEST as u64));
        reader.read_line(&mut answer).await?;
        anyhow::Ok(answer)
    };
    let answer = tokio::time::timeout(limit, exchange)
        .await
        .context("the tunnel service did not answer in time")??;
    anyhow::ensure!(!answer.is_empty(), "the tunnel service sent no answer");
    Ok(answer)
}

/// The process and the user at the other end of the socket.
fn credentials(stream: &UnixStream) -> (u32, u32) {
    match stream.peer_cred() {
        Ok(cred) => (
            cred.pid().and_then(|p| u32::try_from(p).ok()).unwrap_or(0),
            cred.uid(),
        ),
        Err(_) => (0, u32::MAX),
    }
}

/// Connects to the socket at `path`; the service is a root process, whatever else listens there is not.
async fn connect(path: &Path) -> io::Result<(UnixStream, u32, u32)> {
    let stream = UnixStream::connect(path).await?;
    let (pid, euid) = credentials(&stream);
    Ok((stream, pid, euid))
}

/// One command to the service at `path`; the other end must be a root process, or the line is not sent.
pub(crate) async fn ask_at(path: &Path, cmd: Cmd) -> anyhow::Result<Reply> {
    let (stream, _, euid) = connect(path)
        .await
        .context("the tunnel service is not reachable")?;
    anyhow::ensure!(euid == 0, NOT_SERVICE);
    let limit = match cmd {
        Cmd::Stop | Cmd::Release => EXCHANGE_STOP,
        _ => EXCHANGE,
    };
    parse_reply(&talk(stream, &cmd.word(), limit).await?)
}

/// `status`, `stop`, `reload`, `release` or `hold` to the service.
pub(crate) async fn ask(cmd: Cmd) -> anyhow::Result<Reply> {
    ask_at(Path::new(SOCKET), cmd).await
}

/// Connects and asks `status`, to learn who serves the socket and which protocol it speaks.
async fn peer() -> Peer {
    let (stream, pid, euid) = match connect(Path::new(SOCKET)).await {
        Ok(found) => found,
        Err(e) => return refusal(e.kind()),
    };
    let answer = match euid {
        0 => status_of(stream).await,
        _ => Answer::None,
    };
    Peer::Connected { pid, euid, answer }
}

async fn status_of(stream: UnixStream) -> Answer {
    match talk(stream, &Cmd::Status.word(), EXCHANGE).await {
        Ok(text) => answer_of(&text),
        Err(_) => Answer::None,
    }
}

fn launchctl_loaded() -> bool {
    Command::new("/bin/launchctl")
        .args(["print", &format!("system/{LABEL}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The system under a start.
struct Sys {
    handle: tokio::runtime::Handle,
    began: Instant,
}

impl Machine for Sys {
    fn look(&mut self) -> (PipeOpen, ServiceState) {
        let peer = self.handle.block_on(peer());
        let missing = peer == Peer::Missing;
        let loaded = missing && launchctl_loaded();
        let plist = missing && Path::new(PLIST).exists();
        classify(Raw {
            peer,
            loaded,
            plist,
        })
    }

    fn send(&mut self, line: &str) -> Result<(), ElevateError> {
        let sent = self.handle.block_on(async {
            let (stream, _, euid) = connect(Path::new(SOCKET)).await?;
            anyhow::ensure!(euid == 0, NOT_SERVICE);
            talk(stream, line, EXCHANGE).await
        });
        match sent {
            Ok(text) => answer_result(&text),
            Err(e) => Err(os(&e.to_string())),
        }
    }

    fn install(&mut self) -> Result<(), ElevateError> {
        install()
    }

    fn elapsed(&self) -> Duration {
        self.began.elapsed()
    }

    fn pause(&mut self) {
        std::thread::sleep(WAIT_STEP);
    }
}

/// Sends `line` (a `start`) to the service, installing it with one password window when it is not there or is
/// old, and waits for it to come up. Runs on a thread of its own (`spawn_blocking`).
pub(crate) fn start_through_service(line: &str) -> Result<(), ElevateError> {
    let mut sys = Sys {
        handle: tokio::runtime::Handle::current(),
        began: Instant::now(),
    };
    start_with(&mut sys, line)
}

/// The password window that installs the service for the user of this process.
fn install() -> Result<(), ElevateError> {
    // SAFETY: `getuid` takes no arguments and cannot fail.
    let uid = unsafe { libc::getuid() };
    let exe = std::env::current_exe().map_err(ElevateError::Os)?;
    let argv = ["tunnel-service", "install", "--user", &uid.to_string()].map(str::to_string);
    super::admin_spawn(&exe, &argv)
}
