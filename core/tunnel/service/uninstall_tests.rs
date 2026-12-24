use super::{uninstall, Found, UninstallEnv, NOT_INSTALLED, REMOVED};
use crate::cli::exit::exit_code;

/// An environment that records what was called.
struct Fake {
    found: Found,
    calls: Vec<&'static str>,
    wait_ok: bool,
    delete_ok: bool,
}

impl Fake {
    fn new(found: Found) -> Self {
        Self {
            found,
            calls: Vec::new(),
            wait_ok: true,
            delete_ok: true,
        }
    }
}

impl UninstallEnv for Fake {
    fn state(&mut self) -> anyhow::Result<Found> {
        self.calls.push("state");
        Ok(self.found)
    }
    fn stop(&mut self) -> anyhow::Result<()> {
        self.calls.push("stop");
        Ok(())
    }
    fn wait_stopped(&mut self) -> anyhow::Result<()> {
        self.calls.push("wait_stopped");
        anyhow::ensure!(self.wait_ok, "still stopping");
        Ok(())
    }
    fn delete(&mut self) -> anyhow::Result<()> {
        self.calls.push("delete");
        anyhow::ensure!(self.delete_ok, "refused");
        Ok(())
    }
    fn delete_parameters(&mut self) -> anyhow::Result<()> {
        self.calls.push("delete_parameters");
        Ok(())
    }
}

#[test]
fn uninstall_running_service_stops_deletes_and_clears_parameters() {
    let mut env = Fake::new(Found::Running);
    assert_eq!(uninstall(&mut env).unwrap(), REMOVED);
    let want = [
        "state",
        "stop",
        "wait_stopped",
        "delete",
        "delete_parameters",
    ];
    assert_eq!(env.calls, want);
}

#[test]
fn uninstall_stopped_service_skips_stop() {
    let mut env = Fake::new(Found::Stopped);
    assert_eq!(uninstall(&mut env).unwrap(), REMOVED);
    assert_eq!(env.calls, ["state", "delete", "delete_parameters"]);
}

#[test]
fn uninstall_without_service_touches_nothing() {
    let mut env = Fake::new(Found::Absent);
    assert_eq!(uninstall(&mut env).unwrap(), NOT_INSTALLED);
    assert_eq!(env.calls, ["state"]);
}

#[test]
fn uninstall_without_rights_is_a_usage_error() {
    let mut env = Fake::new(Found::NoRights);
    let err = uninstall(&mut env).unwrap_err();
    assert_eq!(env.calls, ["state"]);
    assert_eq!(exit_code(&err), std::process::ExitCode::from(2));
    assert!(err.to_string().contains("as administrator"));
}

#[test]
fn uninstall_marked_service_clears_parameters_only() {
    let mut env = Fake::new(Found::Marked);
    assert_eq!(uninstall(&mut env).unwrap(), REMOVED);
    assert_eq!(env.calls, ["state", "delete_parameters"]);
}

#[test]
fn uninstall_stop_timeout_keeps_service() {
    let mut env = Fake::new(Found::Running);
    env.wait_ok = false;
    let err = uninstall(&mut env).unwrap_err();
    assert_eq!(env.calls, ["state", "stop", "wait_stopped"]);
    assert!(format!("{err:#}").contains("cannot stop the service"));
}

#[test]
fn uninstall_delete_failure_keeps_parameters() {
    let mut env = Fake::new(Found::Stopped);
    env.delete_ok = false;
    assert!(uninstall(&mut env).is_err());
    assert_eq!(env.calls, ["state", "delete"]);
}
