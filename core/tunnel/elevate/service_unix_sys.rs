//! The system calls of `service_unix`: the socket, the peer's credentials, the daemon manager, the install window.

#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::Context;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

use super::command::ElevateError;
use super::service::{answer_result, os, Machine, PipeOpen, ServiceState, NOT_SERVICE, WAIT_STEP};
use super::service_unix::{
    answer_of, classify, connect_patiently, install_checked, outdated, refusal, Answer, Peer, Raw,
};
use crate::tunnel::client::{parse_reply, Cmd, Reply};
#[cfg(target_os = "linux")]
use crate::tunnel::service::linux::install::check_helper_dir;
#[cfg(target_os = "macos")]
use crate::tunnel::service::mac::install::check_helper_dir;
use crate::tunnel::service::proto::{MAX_REQUEST, SOCKET};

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
    let stream = connect_patiently(|| UnixStream::connect(path)).await?;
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

#[cfg(target_os = "linux")]
use super::service_unix_linux::{daemon_loaded, install, UNIT_FILE};
#[cfg(target_os = "macos")]
use super::service_unix_mac::{daemon_loaded, install, UNIT_FILE};

/// The system under a start.
pub(crate) struct Sys {
    handle: tokio::runtime::Handle,
    began: Instant,
    /// The last look found a service of another app version.
    outdated: bool,
}

impl Sys {
    pub(crate) fn new() -> Self {
        Self {
            handle: tokio::runtime::Handle::current(),
            began: Instant::now(),
            outdated: false,
        }
    }
}

/// Whether the service is on this machine: its file is there, or the daemon manager lists it.
pub(crate) fn service_installed() -> bool {
    Path::new(UNIT_FILE).exists() || daemon_loaded()
}

impl Machine for Sys {
    fn look(&mut self) -> (PipeOpen, ServiceState) {
        let peer = self.handle.block_on(peer());
        self.outdated = outdated(peer);
        let missing = peer == Peer::Missing;
        let loaded = missing && daemon_loaded();
        let unit = missing && Path::new(UNIT_FILE).exists();
        classify(Raw { peer, loaded, unit })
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
        install_checked(check_helper_dir, || self.window())
    }

    fn elapsed(&self) -> Duration {
        self.began.elapsed()
    }

    fn pause(&mut self) {
        std::thread::sleep(WAIT_STEP);
    }
}

impl Sys {
    /// The password window of the system that installs the service.
    fn window(&mut self) -> Result<(), ElevateError> {
        #[cfg(target_os = "linux")]
        {
            // The Linux helper has no window text to change.
            let _ = self.outdated;
            install()
        }
        #[cfg(target_os = "macos")]
        install(self.outdated)
    }
}
