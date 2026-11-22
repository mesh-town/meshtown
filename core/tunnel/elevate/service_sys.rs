//! The system calls of `service`: the service manager, the pipe, the token of this process.

#![cfg(windows)]

use std::io;
use std::os::windows::io::AsRawHandle;
use std::time::{Duration, Instant};

use anyhow::Context;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use windows_service::service::{ServiceAccess, ServiceState as Scm};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use super::command::ElevateError;
use super::service::{next_step, PipeOpen, ServiceState, Step};
use crate::tunnel::client::{parse_reply, Cmd, Reply};
use crate::tunnel::service::proto::{MAX_REQUEST, PIPE, SERVICE};

const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_PIPE_BUSY: i32 = 231;

/// How long the service gets to come up, from the start and again after the install.
const WAIT: Duration = Duration::from_secs(20);
const WAIT_STEP: Duration = Duration::from_millis(500);
/// How long one exchange may take; `stop` waits for the tunnel to be taken down.
const EXCHANGE: Duration = Duration::from_secs(5);
const EXCHANGE_STOP: Duration = Duration::from_secs(12);

const NOT_SERVICE: &str = "the pipe is not served by the tunnel service";
const NOT_STARTED: &str = "the VPN service did not start";

/// The pipe, and the open end of it if it opened.
fn open_pipe() -> (PipeOpen, Option<NamedPipeClient>) {
    match ClientOptions::new().open(PIPE) {
        Ok(client) => {
            let server = server_pid(&client).unwrap_or(0);
            (PipeOpen::Open { server }, Some(client))
        }
        Err(e) => (refusal(&e), None),
    }
}

fn refusal(e: &io::Error) -> PipeOpen {
    match e.raw_os_error() {
        Some(ERROR_PIPE_BUSY) => PipeOpen::Busy,
        Some(ERROR_ACCESS_DENIED) => PipeOpen::Denied,
        _ => PipeOpen::Missing,
    }
}

fn server_pid(client: &NamedPipeClient) -> Option<u32> {
    let mut pid = 0u32;
    // SAFETY: the handle is the open pipe of `client`; `pid` is a valid out pointer.
    let ok = unsafe { GetNamedPipeServerProcessId(client.as_raw_handle(), &mut pid) };
    (ok != 0).then_some(pid)
}

/// What the service manager says; a service that cannot be looked at counts as absent.
fn service_state() -> ServiceState {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT);
    let service = manager.and_then(|m| m.open_service(SERVICE, ServiceAccess::QUERY_STATUS));
    match service.and_then(|s| s.query_status()) {
        Ok(status) => match status.current_state {
            Scm::Running => ServiceState::Running(status.process_id.unwrap_or(0)),
            Scm::StartPending => ServiceState::Starting,
            _ => ServiceState::Stopped,
        },
        Err(_) => ServiceState::Absent,
    }
}

/// The SID of the user of this process, in its string form.
fn own_sid() -> io::Result<String> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: the pseudo handle of this process is valid; `token` is a valid out pointer, closed below.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let sid = sid_of_token(token);
    // SAFETY: the token was opened above and is closed once.
    unsafe { CloseHandle(token) };
    sid
}

fn sid_of_token(token: HANDLE) -> io::Result<String> {
    let mut len = 0u32;
    // SAFETY: the first call only asks how much room the answer needs.
    unsafe { GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut len) };
    // Eight-byte units, so that the `TOKEN_USER` at the start is aligned.
    let mut buf = vec![0u64; (len as usize).div_ceil(8).max(1)];
    // SAFETY: `buf` has at least `len` bytes.
    let ok =
        unsafe { GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), len, &mut len) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call filled `buf` with a `TOKEN_USER`, whose SID points into the same buffer.
    let sid = unsafe { (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: `sid` is valid while `buf` lives; `text` is a valid out pointer, freed below.
    if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `text` is a NUL-terminated wide string allocated by the call above, freed once.
    unsafe {
        let mut n = 0;
        while *text.add(n) != 0 {
            n += 1;
        }
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, n));
        LocalFree(text.cast());
        Ok(sid)
    }
}

/// One exchange over an open pipe: the request line, the answer line.
async fn talk(client: NamedPipeClient, line: &str, limit: Duration) -> anyhow::Result<String> {
    let exchange = async {
        let mut client = client;
        client.write_all(format!("{line}\n").as_bytes()).await?;
        let mut answer = String::new();
        let mut reader = BufReader::new(client.take(MAX_REQUEST as u64));
        reader.read_line(&mut answer).await?;
        anyhow::Ok(answer)
    };
    let answer = tokio::time::timeout(limit, exchange)
        .await
        .context("the tunnel service did not answer in time")??;
    anyhow::ensure!(!answer.is_empty(), "the tunnel service sent no answer");
    Ok(answer)
}

/// `status`, `stop` or `reload` to the service; the pipe must be served by the service itself.
pub(crate) async fn ask(cmd: Cmd) -> anyhow::Result<Reply> {
    let (pipe, client) = open_pipe();
    let step = next_step(pipe, service_state(), true);
    let client = match (step, client) {
        (Step::Send, Some(client)) => client,
        (Step::Fail, _) => anyhow::bail!(NOT_SERVICE),
        _ => anyhow::bail!("the tunnel service is not reachable"),
    };
    let limit = match cmd {
        Cmd::Stop => EXCHANGE_STOP,
        _ => EXCHANGE,
    };
    parse_reply(&talk(client, cmd.word(), limit).await?)
}

/// Sends `line` (a `start`) to the service, installing it with one UAC window when it is not there, and waits for
/// it to come up. Runs on a thread of its own (`spawn_blocking`), so it may block on the runtime's handle.
pub(crate) fn start_through_service(line: &str) -> Result<(), ElevateError> {
    let handle = tokio::runtime::Handle::current();
    let mut installed = false;
    let mut deadline = Instant::now() + WAIT;
    loop {
        let (pipe, client) = handle.block_on(async { open_pipe() });
        match (next_step(pipe, service_state(), installed), client) {
            (Step::Send, Some(client)) => return send(&handle, client, line),
            (Step::Fail, _) => return Err(os(NOT_SERVICE)),
            (Step::Install, _) => {
                install()?;
                installed = true;
                deadline = Instant::now() + WAIT;
            }
            _ if Instant::now() >= deadline => return Err(os(NOT_STARTED)),
            _ => std::thread::sleep(WAIT_STEP),
        }
    }
}

fn send(
    handle: &tokio::runtime::Handle,
    client: NamedPipeClient,
    line: &str,
) -> Result<(), ElevateError> {
    let answer = handle.block_on(talk(client, line, EXCHANGE));
    let reply = answer.and_then(|text| parse_reply(&text));
    reply.map(|_| ()).map_err(|e| os(&e.to_string()))
}

fn os(why: &str) -> ElevateError {
    ElevateError::Os(io::Error::other(why.to_string()))
}

/// The UAC window that installs the service for the user of this process.
fn install() -> Result<(), ElevateError> {
    let sid = own_sid().map_err(ElevateError::Os)?;
    let exe = std::env::current_exe().map_err(ElevateError::Os)?;
    let argv = ["tunnel-service", "install", "--user", sid.as_str()].map(str::to_string);
    super::windows::spawn(&exe, &argv)
}
