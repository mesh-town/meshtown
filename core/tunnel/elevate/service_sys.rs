//! The system calls of `service`: the service manager, the pipe, the token of this process.

#![cfg(windows)]

use std::io;
use std::os::windows::io::AsRawHandle;
use std::time::{Duration, Instant};

use anyhow::Context;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::NamedPipeClient;
use windows_service::service::{ServiceAccess, ServiceState as Scm};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, OPEN_EXISTING, SECURITY_IDENTIFICATION,
    SECURITY_SQOS_PRESENT,
};
use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use super::command::ElevateError;
use super::service::{
    answer_result, install_check, next_step, open_patiently, os, refusal, Machine, PipeOpen,
    ServiceState, Step, NOT_SERVICE, WAIT_STEP,
};
use crate::tunnel::client::{parse_reply, Cmd, Reply};
use crate::tunnel::service::policy::USER_PIPE_ACCESS;
use crate::tunnel::service::program_files;
use crate::tunnel::service::proto::{MAX_REQUEST, PIPE, SERVICE};

/// How long one exchange may take; `stop` waits for the tunnel to be taken down.
const EXCHANGE: Duration = Duration::from_secs(5);
const EXCHANGE_STOP: Duration = Duration::from_secs(12);

/// Opens the pipe with exactly the access the service's security descriptor grants (`GENERIC_WRITE` would ask for
/// the right to create an instance too, and be refused). The server of the pipe must not act as this user:
/// `SECURITY_IDENTIFICATION` allows identification only, no impersonation.
fn open_handle() -> io::Result<HANDLE> {
    let name: Vec<u16> = PIPE.encode_utf16().chain([0]).collect();
    let flags = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
    // SAFETY: a NUL-terminated name, no security attributes, no template; the result is checked.
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            USER_PIPE_ACCESS,
            0,
            std::ptr::null(),
            OPEN_EXISTING,
            flags,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    Ok(handle)
}

/// The pipe, and the open end of it if it opened. Needs a runtime context.
fn open_pipe() -> (PipeOpen, Option<NamedPipeClient>) {
    let client = open_handle().and_then(|handle| {
        // SAFETY: the handle is a pipe client end opened for overlapped use above, and passes to the client.
        unsafe { NamedPipeClient::from_raw_handle(handle) }
    });
    match client {
        Ok(client) => {
            let server = server_pid(&client).unwrap_or(0);
            (PipeOpen::Open { server }, Some(client))
        }
        Err(e) => (refusal(e.raw_os_error()), None),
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

/// Error code of `OpenServiceW` when no service has this name.
const ERROR_SERVICE_DOES_NOT_EXIST: i32 = 1060;

/// Whether the tunnel service is on this machine. Only "no such service" counts as absent: when the service manager
/// cannot be asked, the answer stays "there", and the node still sends the release.
pub(crate) fn service_installed() -> bool {
    installed_by_name(SERVICE)
}

fn installed_by_name(name: &str) -> bool {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT);
    let service = manager.and_then(|m| m.open_service(name, ServiceAccess::QUERY_STATUS));
    present(&service)
}

/// Whether the result of opening a service says the service is there. Only "no such service" says it is not.
fn present<T>(opened: &Result<T, windows_service::Error>) -> bool {
    !matches!(opened, Err(e) if no_such_service(e))
}

/// Whether the error says "no service has this name". Any other error keeps the service counted as there.
fn no_such_service(error: &windows_service::Error) -> bool {
    matches!(error, windows_service::Error::Winapi(e) if e.raw_os_error() == Some(ERROR_SERVICE_DOES_NOT_EXIST))
}

/// The SID of this process's user, in its string form.
fn own_sid() -> io::Result<String> {
    // SAFETY: the pseudo handle of this process needs no check and no close.
    user_of(unsafe { GetCurrentProcess() })
}

/// The SID of the user of `process`, in its string form. `process` is an open handle with the right to query it.
pub(crate) fn user_of(process: HANDLE) -> io::Result<String> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: `process` is open, by the contract of this function; `token` is a valid out pointer, closed below.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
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

/// `status`, `stop`, `reload`, `release` or `hold` to the service; the pipe must be served by the service itself.
pub(crate) async fn ask(cmd: Cmd) -> anyhow::Result<Reply> {
    let (pipe, client) = open_patiently(open_pipe).await;
    let step = next_step(pipe, service_state(), true);
    let client = match (step, client) {
        (Step::Send, Some(client)) => client,
        (Step::Fail, _) => anyhow::bail!(NOT_SERVICE),
        _ => anyhow::bail!("the tunnel service is not reachable"),
    };
    let limit = match cmd {
        Cmd::Stop | Cmd::Release => EXCHANGE_STOP,
        _ => EXCHANGE,
    };
    parse_reply(&talk(client, &cmd.word(), limit).await?)
}

/// The system under a start: the open end of the pipe is kept between `look` and `send`.
pub(crate) struct Sys {
    handle: tokio::runtime::Handle,
    began: Instant,
    client: Option<NamedPipeClient>,
}

impl Sys {
    pub(crate) fn new() -> Self {
        Self {
            handle: tokio::runtime::Handle::current(),
            began: Instant::now(),
            client: None,
        }
    }
}

impl Machine for Sys {
    fn look(&mut self) -> (PipeOpen, ServiceState) {
        let (pipe, client) = self.handle.block_on(async { open_pipe() });
        self.client = client;
        (pipe, service_state())
    }

    fn send(&mut self, line: &str) -> Result<(), ElevateError> {
        let client = self.client.take().ok_or_else(|| os(NOT_SERVICE))?;
        match self.handle.block_on(talk(client, line, EXCHANGE)) {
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

/// The UAC window that installs the service for the user of this process. A program outside Program Files gets
/// no window: the service would refuse it.
fn install() -> Result<(), ElevateError> {
    let sid = own_sid().map_err(ElevateError::Os)?;
    let exe = std::env::current_exe().map_err(ElevateError::Os)?;
    from_program_files(&exe)?;
    let argv = ["tunnel-service", "install", "--user", sid.as_str()].map(str::to_string);
    super::windows::spawn(&exe, &argv)
}

/// When the system does not tell where Program Files is, the elevated install has the last word.
fn from_program_files(exe: &std::path::Path) -> Result<(), ElevateError> {
    let Ok(folder) = program_files() else {
        return Ok(());
    };
    install_check(&exe.to_string_lossy(), &folder)
}

#[cfg(test)]
#[path = "service_sys_tests.rs"]
mod tests;
