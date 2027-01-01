//! `tunnel-service run` on Windows: the dispatcher of the service manager, the stop and shutdown signals, the
//! report of the state. The start has an order: the saved protection is armed, then the pipe is made, then the
//! service reports `RUNNING`. Thus the protection does not wait for the pipe.

#![cfg(windows)]

use std::ffi::OsString;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::Context;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio_util::sync::CancellationToken;
use windows_service::service::{
    ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{
    self, ServiceControlHandlerResult, ServiceStatusHandle,
};
use windows_service::service_dispatcher;

use super::install_sys::local_app_data;
use super::pipe_sys::{accept_loop, Pipe, Reload};
use super::registry::read_users;
use crate::tunnel::service::log_file;
use crate::tunnel::service::policy::pipe_sddl;
use crate::tunnel::service::proto::SERVICE;
use crate::tunnel::service::real::SystemRunner;
use crate::tunnel::service::session::Sessions;

/// The runtime of the process, for the thread the service manager calls the service on.
static RUNTIME: OnceLock<tokio::runtime::Handle> = OnceLock::new();

/// How long the service manager is told a start or a stop may take.
const PENDING: Duration = Duration::from_secs(20);

/// How long the control to read the users again waits for the accept loop.
const RELOAD_WAIT: Duration = Duration::from_secs(5);

windows_service::define_windows_service!(ffi_service_main, service_main);

/// Gives the process to the service manager until the service is stopped.
pub(crate) async fn run() -> anyhow::Result<()> {
    let _ = RUNTIME.set(tokio::runtime::Handle::current());
    keep_log();
    crate::node::output::spawn_blocking(|| service_dispatcher::start(SERVICE, ffi_service_main))
        .await
        .context("the service thread failed")?
        .context("this command is started by the service manager, not by hand")
}

/// Sends the output of the service to a file in its own profile; without the folder the service runs without a file.
fn keep_log() {
    let dir = local_app_data()
        .map(|base| std::path::Path::new(&base).join("MeshTown"))
        .and_then(|dir| Ok(std::fs::create_dir_all(&dir).map(|()| dir)?));
    match dir {
        Ok(dir) => log_file::keep(&dir),
        Err(e) => tracing::warn!("no folder for the log of the service: {e:#}"),
    }
}

fn service_main(_arguments: Vec<OsString>) {
    let stop = CancellationToken::new();
    let signal = stop.clone();
    let (reload_tx, reload_rx) = tokio::sync::mpsc::unbounded_channel::<Reload>();
    let on_control = move |control| match control {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            signal.cancel();
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::ParamChange => {
            ask_reload(&reload_tx);
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    };
    let Ok(status) = service_control_handler::register(SERVICE, on_control) else {
        return;
    };
    report(
        &status,
        ServiceState::StartPending,
        ServiceExitCode::Win32(0),
    );
    let code = match serve(&status, stop, reload_rx) {
        Ok(()) => ServiceExitCode::Win32(0),
        Err(e) => {
            tracing::error!("the tunnel service stops: {e:#}");
            ServiceExitCode::ServiceSpecific(1)
        }
    };
    report(&status, ServiceState::Stopped, code);
}

/// Asks the accept loop to read the users again and waits for it (up to `RELOAD_WAIT`), so that whoever sent
/// the control finds the new list in force when the call returns.
fn ask_reload(requests: &UnboundedSender<Reload>) {
    let (done, answered) = std::sync::mpsc::channel();
    if requests.send(done).is_ok() {
        let _ = answered.recv_timeout(RELOAD_WAIT);
    }
}

/// The life of the service from its start to the end of the tunnel.
fn serve(
    status: &ServiceStatusHandle,
    stop: CancellationToken,
    reload_rx: UnboundedReceiver<Reload>,
) -> anyhow::Result<()> {
    let runtime = RUNTIME.get().context("no runtime for the service")?;
    let sessions = Arc::new(Sessions::new(SystemRunner));
    let arm = || {
        let _in_runtime = runtime.enter();
        sessions.resume();
    };
    let open = || {
        let sddl = pipe_sddl(&read_users()).context("no valid user is recorded for the service")?;
        let pipe = Pipe::new(&sddl).context("cannot make the access list of the pipe")?;
        let _in_runtime = runtime.enter();
        let first = pipe
            .instance(true)
            .context("cannot make the pipe (the name is taken?)")?;
        Ok((pipe, first))
    };
    let running = || report(status, ServiceState::Running, ServiceExitCode::Win32(0));
    let (pipe, first) = start_up(arm, open, running)?;
    runtime.block_on(accept_loop(pipe, first, sessions.clone(), stop, reload_rx));
    report(status, ServiceState::StopPending, ServiceExitCode::Win32(0));
    runtime.block_on(sessions.shutdown());
    Ok(())
}

/// The steps of the start, in their order. A failed `open` is not reported as running.
fn start_up<T>(
    arm: impl FnOnce(),
    open: impl FnOnce() -> anyhow::Result<T>,
    running: impl FnOnce(),
) -> anyhow::Result<T> {
    arm();
    let opened = open()?;
    running();
    Ok(opened)
}

fn report(status: &ServiceStatusHandle, state: ServiceState, exit_code: ServiceExitCode) {
    let pending = matches!(
        state,
        ServiceState::StartPending | ServiceState::StopPending
    );
    let accepted = match state {
        ServiceState::Running => {
            ServiceControlAccept::STOP
                | ServiceControlAccept::SHUTDOWN
                | ServiceControlAccept::PARAM_CHANGE
        }
        _ => ServiceControlAccept::empty(),
    };
    let next = ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted: accepted,
        exit_code,
        checkpoint: u32::from(pending),
        wait_hint: if pending {
            PENDING
        } else {
            Duration::default()
        },
        process_id: None,
    };
    if let Err(e) = status.set_service_status(next) {
        tracing::warn!("cannot report the state to the service manager: {e}");
    }
}

#[cfg(test)]
#[path = "scm_tests.rs"]
mod tests;
