//! The system side of `install` and of the service's list of users: the service manager, the registry, the
//! Program Files folder, the SID check.

#![cfg(windows)]

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStrExt;
use std::time::{Duration, Instant};

use anyhow::Context;
use windows_service::service::{
    Service, ServiceAccess, ServiceAction, ServiceActionType, ServiceErrorControl,
    ServiceFailureActions, ServiceFailureResetPeriod, ServiceInfo, ServiceStartType, ServiceState,
    ServiceType,
};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::ConvertStringSidToSidW;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Services::{
    ControlService, SERVICE_CONTROL_PARAMCHANGE, SERVICE_STATUS,
};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_ProgramFiles, SHGetKnownFolderPath,
};

use super::registry::{read_users, write_users};
use crate::tunnel::service::install::{Env, Svc};
use crate::tunnel::service::proto::SERVICE;

const DISPLAY_NAME: &str = "Mesh Town VPN";
const DESCRIPTION: &str =
    "Holds the Mesh Town VPN tunnel for the users who were let in at install time.";
const WAIT: Duration = Duration::from_secs(15);
const ERROR_SERVICE_DOES_NOT_EXIST: i32 = 1060;
const ERROR_SERVICE_ALREADY_RUNNING: i32 = 1056;

fn wide(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain([0]).collect()
}

/// Whether the system takes `sid` for a SID.
pub(crate) fn sid_is_valid(sid: &str) -> bool {
    let mut raw: *mut std::ffi::c_void = std::ptr::null_mut();
    // SAFETY: a NUL-terminated string and a valid out pointer; the SID is freed below.
    let ok = unsafe { ConvertStringSidToSidW(wide(sid).as_ptr(), &mut raw) };
    if ok != 0 {
        // SAFETY: the SID was allocated by the call above and is freed once.
        unsafe { LocalFree(raw) };
    }
    ok != 0
}

/// The Program Files folder of the machine, from the system and not from the environment of the user.
pub(crate) fn program_files() -> anyhow::Result<String> {
    known_folder(&FOLDERID_ProgramFiles)
}

/// The local data folder of the account the process runs as (for the service, the system account).
pub(crate) fn local_app_data() -> anyhow::Result<String> {
    known_folder(&FOLDERID_LocalAppData)
}

fn known_folder(id: &GUID) -> anyhow::Result<String> {
    let mut path: *mut u16 = std::ptr::null_mut();
    // SAFETY: a known folder id, no flags, no token (the folder of the machine); `path` is a valid out pointer.
    let hr = unsafe { SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut path) };
    anyhow::ensure!(
        hr >= 0 && !path.is_null(),
        "SHGetKnownFolderPath failed ({hr:#x})"
    );
    // SAFETY: on success `path` is a NUL-terminated wide string, freed once with `CoTaskMemFree`.
    unsafe {
        let mut n = 0;
        while *path.add(n) != 0 {
            n += 1;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(path, n));
        CoTaskMemFree(path.cast());
        Ok(text)
    }
}

fn is_missing(e: &windows_service::Error) -> bool {
    matches!(e, windows_service::Error::Winapi(io) if io.raw_os_error() == Some(ERROR_SERVICE_DOES_NOT_EXIST))
}

/// The real environment of `install`.
pub(crate) struct Sys {
    manager: ServiceManager,
}

impl Sys {
    pub(crate) fn new() -> anyhow::Result<Self> {
        let access = ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE;
        let manager = ServiceManager::local_computer(None::<&str>, access)
            .context("cannot reach the service manager (administrator rights are needed)")?;
        Ok(Self { manager })
    }

    /// The rights on the service: one set for opening and for creating, so the restart after a failure
    /// (which needs `START`) can be set on a service just created.
    const ACCESS: ServiceAccess = ServiceAccess::QUERY_STATUS
        .union(ServiceAccess::START)
        .union(ServiceAccess::STOP)
        .union(ServiceAccess::CHANGE_CONFIG)
        .union(ServiceAccess::PAUSE_CONTINUE);

    /// The service, `None` when it is not there.
    fn open(&self) -> anyhow::Result<Option<Service>> {
        match self.manager.open_service(SERVICE, Self::ACCESS) {
            Ok(service) => Ok(Some(service)),
            Err(e) if is_missing(&e) => Ok(None),
            Err(e) => Err(e).context("cannot open the service"),
        }
    }

    fn must_open(&self) -> anyhow::Result<Service> {
        self.open()?.context("the service is not there")
    }

    fn wait_for(&self, goal: impl Fn(ServiceState) -> bool) -> anyhow::Result<()> {
        let service = self.must_open()?;
        let began = Instant::now();
        loop {
            let state = service.query_status()?.current_state;
            if goal(state) {
                return Ok(());
            }
            anyhow::ensure!(
                began.elapsed() < WAIT,
                "the service did not reach the state in time ({state:?})"
            );
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

fn info(exe: &str) -> ServiceInfo {
    ServiceInfo {
        name: OsString::from(SERVICE),
        display_name: OsString::from(DISPLAY_NAME),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe.into(),
        launch_arguments: vec!["tunnel-service".into(), "run".into()],
        dependencies: Vec::new(),
        account_name: None,
        account_password: None,
    }
}

/// A restart five seconds after a failure, three times; the count is forgotten after a day.
fn failure_actions() -> ServiceFailureActions {
    let restart = ServiceAction {
        action_type: ServiceActionType::Restart,
        delay: Duration::from_secs(5),
    };
    ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(24 * 3600)),
        reboot_msg: None,
        command: None,
        actions: Some(vec![restart.clone(), restart.clone(), restart]),
    }
}

impl Env for Sys {
    fn exe(&self) -> anyhow::Result<String> {
        let exe = std::env::current_exe()?;
        exe.into_os_string()
            .into_string()
            .map_err(|_| anyhow::anyhow!("the path is not text"))
    }

    fn program_files(&self) -> anyhow::Result<String> {
        program_files()
    }

    fn sid_valid(&self, sid: &str) -> bool {
        sid_is_valid(sid)
    }

    fn state(&mut self) -> anyhow::Result<Svc> {
        let Some(service) = self.open()? else {
            return Ok(Svc::Absent);
        };
        let svc = match service.query_status()?.current_state {
            ServiceState::Stopped | ServiceState::StopPending => Svc::Stopped,
            _ => Svc::Running,
        };
        Ok(svc)
    }

    fn create(&mut self, exe: &str) -> anyhow::Result<()> {
        let service = match self.open()? {
            Some(service) => {
                service
                    .change_config(&info(exe))
                    .context("cannot rewrite the service")?;
                service
            }
            None => self
                .manager
                .create_service(&info(exe), Self::ACCESS)
                .context("cannot create the service")?,
        };
        service
            .update_failure_actions(failure_actions())
            .context("cannot set the restart after a failure")?;
        service
            .set_description(DESCRIPTION)
            .context("cannot set the description")
    }

    fn users(&mut self) -> anyhow::Result<Vec<String>> {
        Ok(read_users())
    }

    fn set_users(&mut self, users: &[String]) -> anyhow::Result<()> {
        write_users(users)
    }

    fn start(&mut self) -> anyhow::Result<()> {
        self.wait_for(|s| s != ServiceState::StopPending)?;
        match self.must_open()?.start::<&OsStr>(&[]) {
            Err(windows_service::Error::Winapi(e))
                if e.raw_os_error() == Some(ERROR_SERVICE_ALREADY_RUNNING) =>
            {
                Ok(())
            }
            other => other.context("cannot start the service"),
        }
    }

    fn reload(&mut self) -> anyhow::Result<()> {
        let service = self.must_open()?;
        // SAFETY: SERVICE_STATUS is plain data, all zeros is a valid value for the out parameter.
        let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
        // SAFETY: the handle is the open service, which outlives the call; `status` is a valid out pointer.
        let ok = unsafe {
            ControlService(
                service.raw_handle() as _,
                SERVICE_CONTROL_PARAMCHANGE,
                &mut status,
            )
        };
        anyhow::ensure!(
            ok != 0,
            "the service refused to read its users again: {}",
            std::io::Error::last_os_error()
        );
        Ok(())
    }

    fn restart(&mut self) -> anyhow::Result<()> {
        // A stop of a service that is not running fails; the wait below tells whether it is down.
        let _ = self.must_open()?.stop();
        self.wait_for(|s| s == ServiceState::Stopped)?;
        self.start()
    }

    fn wait_running(&mut self) -> anyhow::Result<()> {
        self.wait_for(|s| s == ServiceState::Running)
    }
}
