//! The system side of `uninstall` on Windows: the service manager and the registry.

#![cfg(windows)]

use std::time::{Duration, Instant};

use anyhow::Context;
use windows_service::service::{Service, ServiceAccess, ServiceState};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

use super::registry::delete_parameters;
use crate::tunnel::service::proto::SERVICE;
use crate::tunnel::service::uninstall::{Found, UninstallEnv};

const WAIT: Duration = Duration::from_secs(15);
const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_SERVICE_DOES_NOT_EXIST: i32 = 1060;
const ERROR_SERVICE_MARKED_FOR_DELETE: i32 = 1072;

/// The real environment of `uninstall`.
pub(crate) struct Sys {
    manager: ServiceManager,
}

/// How a failed call of the service manager reads for `uninstall`.
fn found_for(e: &windows_service::Error) -> Option<Found> {
    let windows_service::Error::Winapi(io) = e else {
        return None;
    };
    match io.raw_os_error() {
        Some(ERROR_SERVICE_DOES_NOT_EXIST) => Some(Found::Absent),
        Some(ERROR_ACCESS_DENIED) => Some(Found::NoRights),
        Some(ERROR_SERVICE_MARKED_FOR_DELETE) => Some(Found::Marked),
        _ => None,
    }
}

impl Sys {
    /// Opens the manager with the right to connect only: it opens without administrator rights too.
    pub(crate) fn new() -> anyhow::Result<Self> {
        let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
            .context("cannot reach the service manager")?;
        Ok(Self { manager })
    }

    const ACCESS: ServiceAccess = ServiceAccess::QUERY_STATUS
        .union(ServiceAccess::STOP)
        .union(ServiceAccess::DELETE);

    fn open(&self) -> Result<Service, windows_service::Error> {
        self.manager.open_service(SERVICE, Self::ACCESS)
    }

    fn must_open(&self) -> anyhow::Result<Service> {
        self.open().context("cannot open the service")
    }
}

impl UninstallEnv for Sys {
    fn state(&mut self) -> anyhow::Result<Found> {
        let service = match self.open() {
            Ok(service) => service,
            Err(e) => return found_for(&e).ok_or(e).context("cannot open the service"),
        };
        match service.query_status()?.current_state {
            ServiceState::Stopped => Ok(Found::Stopped),
            _ => Ok(Found::Running),
        }
    }

    fn stop(&mut self) -> anyhow::Result<()> {
        // A stop of a service that is on its way down fails; the wait tells whether it is down.
        let _ = self.must_open()?.stop();
        Ok(())
    }

    fn wait_stopped(&mut self) -> anyhow::Result<()> {
        let service = self.must_open()?;
        let began = Instant::now();
        loop {
            let state = service.query_status()?.current_state;
            if state == ServiceState::Stopped {
                return Ok(());
            }
            anyhow::ensure!(
                began.elapsed() < WAIT,
                "the service did not stop in time ({state:?})"
            );
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    fn delete(&mut self) -> anyhow::Result<()> {
        match self.must_open()?.delete() {
            Err(e) if found_for(&e) == Some(Found::Marked) => Ok(()),
            other => other.context("cannot delete the service"),
        }
    }

    fn delete_parameters(&mut self) -> anyhow::Result<()> {
        delete_parameters()
    }
}
