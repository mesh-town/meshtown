//! The pipe of the service on Windows: the instances with the access list of `pipe_sddl`, the pid of the client,
//! the loop that takes one connection after another.

#![cfg(windows)]

use std::ffi::c_void;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::windows::named_pipe::{NamedPipeServer, PipeMode, ServerOptions};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio_util::sync::CancellationToken;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
use windows_sys::Win32::Security::{
    SetKernelObjectSecurity, DACL_SECURITY_INFORMATION, SECURITY_ATTRIBUTES,
};
use windows_sys::Win32::System::Pipes::GetNamedPipeClientProcessId;

use super::registry::read_users;
use crate::tunnel::elevate::user_of;
use crate::tunnel::service::caller::Caller;
use crate::tunnel::service::pipe::serve_connection;
use crate::tunnel::service::policy::pipe_sddl;
use crate::tunnel::service::proto::PIPE;
use crate::tunnel::service::real::{Process, SystemRunner};
use crate::tunnel::service::session::Sessions;

/// The revision of the security descriptor string format.
const SDDL_REVISION_1: u32 = 1;
/// How long to wait before another try to make the next instance of the pipe.
const RETRY: Duration = Duration::from_millis(200);

/// A security descriptor from its string form, freed on drop.
struct Descriptor(*mut c_void);

// SAFETY: the descriptor is never changed after it is made; it is only read by the calls that copy it.
unsafe impl Send for Descriptor {}
unsafe impl Sync for Descriptor {}

impl Descriptor {
    fn parse(sddl: &str) -> io::Result<Self> {
        let text: Vec<u16> = sddl.encode_utf16().chain([0]).collect();
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: a NUL-terminated string, valid out pointers (the size is not wanted); freed in `drop`.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION_1,
                &mut raw,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(raw))
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: allocated by the conversion call in `parse`, freed once.
        unsafe { LocalFree(self.0) };
    }
}

/// Makes the instances of the pipe. The access list is one for the whole pipe and is the one the first
/// instance is made with; the instances are opened with the right to change it (`WRITE_DAC`).
pub(crate) struct Pipe {
    descriptor: Descriptor,
}

impl Pipe {
    pub(crate) fn new(sddl: &str) -> io::Result<Self> {
        Ok(Self {
            descriptor: Descriptor::parse(sddl)?,
        })
    }

    /// An instance of the pipe; the first one must be the first of the name, or the creation fails (somebody
    /// else holds the name). Needs a runtime context.
    pub(crate) fn instance(&self, first: bool) -> io::Result<NamedPipeServer> {
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.descriptor.0,
            bInheritHandle: 0,
        };
        let mut options = ServerOptions::new();
        options
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .write_dac(true)
            .pipe_mode(PipeMode::Byte);
        let raw = (&mut attributes as *mut SECURITY_ATTRIBUTES).cast::<c_void>();
        // SAFETY: `raw` points at a valid `SECURITY_ATTRIBUTES` with a valid descriptor that outlives the call.
        unsafe { options.create_with_security_attributes_raw(PIPE, raw) }
    }
}

/// The pid of the process at the other end of a connected instance.
fn client_pid(server: &NamedPipeServer) -> Option<u32> {
    let mut pid = 0u32;
    // SAFETY: the handle is the open pipe of `server`; `pid` is a valid out pointer.
    let ok = unsafe { GetNamedPipeClientProcessId(server.as_raw_handle(), &mut pid) };
    (ok != 0).then_some(pid)
}

/// The caller behind a connection: the process `pid`, held by `process`, and its user.
fn caller_of(pid: u32, process: &Process) -> Caller {
    let user = user_of(process.handle())
        .inspect_err(|e| tracing::warn!("cannot read the user of process {pid}: {e}"))
        .ok();
    Caller { pid, user }
}

/// One connection, on a task of its own. The process of the client is opened first, before anything is read:
/// while the handle is held its pid cannot go to another process.
async fn serve(connected: NamedPipeServer, sessions: Arc<Sessions<SystemRunner>>) {
    let Some(pid) = client_pid(&connected) else {
        return;
    };
    let Some(held) = Process::open(pid) else {
        return;
    };
    let caller = caller_of(pid, &held);
    let handle = |_, line: String| async move { sessions.handle(caller, &line).await };
    serve_connection(connected, pid, handle).await;
}

/// The next instance, made before the connected one is served: the name is never free for a moment. If it
/// cannot be made, the connected one is still served and the making is retried.
async fn replace(pipe: &Pipe, server: &mut NamedPipeServer) -> NamedPipeServer {
    loop {
        match pipe.instance(false) {
            Ok(next) => return std::mem::replace(server, next),
            Err(e) => tracing::error!("cannot make the next instance of the pipe: {e}"),
        }
        tokio::time::sleep(RETRY).await;
    }
}

/// A request to read the users again; the sender is told when it is done.
pub(crate) type Reload = std::sync::mpsc::Sender<()>;

/// Puts the access list of the users now on record on the live pipe. The access list is one for all instances
/// of a name and is set by the first; an instance made with another list does not change it, so the list is
/// changed on the waiting instance (its handle has `WRITE_DAC`). The instance itself stays: the name is never
/// free for a moment.
fn rebuild(pipe: &mut Pipe, server: &NamedPipeServer) -> anyhow::Result<()> {
    let sddl =
        pipe_sddl(&read_users()).ok_or_else(|| anyhow::anyhow!("no valid user is recorded"))?;
    let fresh = Pipe::new(&sddl)?;
    // SAFETY: the handle is the open pipe of `server`, opened with `WRITE_DAC`; the descriptor is valid and
    // outlives the call, and only its access list is read.
    let ok = unsafe {
        SetKernelObjectSecurity(
            server.as_raw_handle(),
            DACL_SECURITY_INFORMATION,
            fresh.descriptor.0,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error().into());
    }
    *pipe = fresh;
    Ok(())
}

/// Takes the users again; a failure leaves the old access list in place. The sender is answered either way.
fn reload(pipe: &mut Pipe, server: &NamedPipeServer, done: Reload) {
    if let Err(e) = rebuild(pipe, server) {
        tracing::error!("cannot read the users again, the old list stays: {e:#}");
    }
    let _ = done.send(());
}

/// Takes connections until `stop`, and at each request on `reload_requests` puts the access list of the users
/// now on record on the live pipe. `first` is the instance that was made before the service reported running.
pub(crate) async fn accept_loop(
    pipe: Pipe,
    first: NamedPipeServer,
    sessions: Arc<Sessions<SystemRunner>>,
    stop: CancellationToken,
    mut reload_requests: UnboundedReceiver<Reload>,
) {
    let mut pipe = pipe;
    let mut server = first;
    loop {
        let connected = tokio::select! {
            _ = stop.cancelled() => return,
            Some(done) = reload_requests.recv() => {
                reload(&mut pipe, &server, done);
                continue;
            }
            result = server.connect() => result,
        };
        if let Err(e) = connected {
            tracing::warn!("the pipe connection failed: {e}");
            tokio::time::sleep(RETRY).await;
            continue;
        }
        let served = replace(&pipe, &mut server).await;
        crate::node::output::spawn(serve(served, sessions.clone()));
    }
}

#[cfg(test)]
#[path = "pipe_sys_tests.rs"]
mod tests;
