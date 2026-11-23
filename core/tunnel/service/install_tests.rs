use super::{install, next_step, Env, Next, Svc};
use crate::cli::exit::{exit_code, UsageError};

const SID: &str = "S-1-5-21-1-2-3-1001";

/// An environment that records what was called.
struct Fake {
    exe: &'static str,
    svc: Svc,
    users: Vec<String>,
    calls: Vec<String>,
    sid_ok: bool,
    reload_ok: bool,
    restart_ok: bool,
}

impl Fake {
    fn new(exe: &'static str, svc: Svc, users: &[&str]) -> Self {
        let users = users.iter().map(|u| u.to_string()).collect();
        Self {
            exe,
            svc,
            users,
            calls: Vec::new(),
            sid_ok: true,
            reload_ok: true,
            restart_ok: true,
        }
    }

    fn note(&mut self, what: &str) -> anyhow::Result<()> {
        self.calls.push(what.to_string());
        Ok(())
    }
}

impl Env for Fake {
    fn exe(&self) -> anyhow::Result<String> {
        Ok(self.exe.to_string())
    }
    fn program_files(&self) -> anyhow::Result<String> {
        Ok(r"C:\Program Files".to_string())
    }
    fn sid_valid(&self, _sid: &str) -> bool {
        self.sid_ok
    }
    fn state(&mut self) -> anyhow::Result<Svc> {
        self.calls.push("state".to_string());
        Ok(self.svc)
    }
    fn create(&mut self, _exe: &str) -> anyhow::Result<()> {
        self.note("create")
    }
    fn users(&mut self) -> anyhow::Result<Vec<String>> {
        Ok(self.users.clone())
    }
    fn set_users(&mut self, users: &[String]) -> anyhow::Result<()> {
        self.users = users.to_vec();
        self.note("set_users")
    }
    fn start(&mut self) -> anyhow::Result<()> {
        self.note("start")
    }
    fn reload(&mut self) -> anyhow::Result<()> {
        self.note("reload")?;
        anyhow::ensure!(self.reload_ok, "refused");
        Ok(())
    }
    fn restart(&mut self) -> anyhow::Result<()> {
        self.note("restart")?;
        anyhow::ensure!(self.restart_ok, "refused");
        Ok(())
    }
    fn wait_running(&mut self) -> anyhow::Result<()> {
        self.note("wait")
    }
}

#[test]
fn outside_program_files_is_refused() {
    for exe in [
        r"C:\Temp\meshtown.exe",
        r"C:\Program Files\..\Temp\meshtown.exe",
        r"C:\Program Files",
        r"\\server\share\meshtown.exe",
    ] {
        let mut env = Fake::new(exe, Svc::Absent, &[]);
        let err = install(&mut env, SID).unwrap_err();
        assert!(err.downcast_ref::<UsageError>().is_some(), "{exe}");
        assert_eq!(
            format!("{:?}", exit_code(&err)),
            format!("{:?}", std::process::ExitCode::from(2)),
            "{exe}"
        );
        assert!(env.calls.is_empty(), "{exe}: {:?}", env.calls);
    }
}

const RUNNING_EXE: &str = r"C:\Program Files\Mesh Town\meshtown.exe";

#[test]
fn next_step_table() {
    let table = [
        (Svc::Running, true, Next::Nothing),
        (Svc::Running, false, Next::Reload),
        (Svc::Stopped, true, Next::Start),
        (Svc::Stopped, false, Next::Start),
        (Svc::Absent, true, Next::Start),
        (Svc::Absent, false, Next::Start),
    ];
    for (svc, known, want) in table {
        assert_eq!(next_step(svc, known), want, "{svc:?} known={known}");
    }
}

#[test]
fn known_user_running_does_nothing() {
    let mut env = Fake::new(RUNNING_EXE, Svc::Running, &[SID]);
    install(&mut env, SID).unwrap();
    assert_eq!(env.calls, ["state", "create", "wait"]);
}

#[test]
fn new_user_reloads_running_service() {
    let mut env = Fake::new(RUNNING_EXE, Svc::Running, &[]);
    install(&mut env, SID).unwrap();
    assert_eq!(
        env.calls,
        ["state", "create", "set_users", "reload", "wait"]
    );
}

#[test]
fn reload_refused_falls_back_to_restart() {
    let mut env = Fake::new(RUNNING_EXE, Svc::Running, &[]);
    env.reload_ok = false;
    install(&mut env, SID).unwrap();
    assert_eq!(
        env.calls,
        ["state", "create", "set_users", "reload", "restart", "wait"]
    );
}

#[test]
fn reload_and_restart_refused_is_an_error() {
    let mut env = Fake::new(RUNNING_EXE, Svc::Running, &[]);
    env.reload_ok = false;
    env.restart_ok = false;
    assert!(install(&mut env, SID).is_err());
    assert_eq!(
        env.calls,
        ["state", "create", "set_users", "reload", "restart"]
    );
}

const EXE: &str = r"C:\Program Files\Mesh Town\meshtown.exe";

fn is_usage_error_2(err: &anyhow::Error) -> bool {
    let two = format!("{:?}", std::process::ExitCode::from(2));
    err.downcast_ref::<UsageError>().is_some() && format!("{:?}", exit_code(err)) == two
}

#[test]
fn invalid_sid_is_refused_before_scm() {
    let mut env = Fake::new(EXE, Svc::Absent, &[]);
    env.sid_ok = false;
    let err = install(&mut env, SID).unwrap_err();
    assert!(is_usage_error_2(&err));
    assert!(env.calls.is_empty(), "{:?}", env.calls);
}

#[test]
fn group_sid_is_refused() {
    for sid in [
        "S-1-1-0",
        "S-1-5-11",
        "S-1-5-4",
        "S-1-5-32-545",
        "S-1-5-18",
        "S-1-5-21-1-2-3",
    ] {
        let mut env = Fake::new(EXE, Svc::Absent, &[]);
        let err = install(&mut env, sid).unwrap_err();
        assert!(is_usage_error_2(&err), "{sid}");
        assert!(env.calls.is_empty(), "{sid}: {:?}", env.calls);
    }
    for sid in ["S-1-12-1-1-2-3-4", "S-1-5-21-1-2-3-1001"] {
        let mut env = Fake::new(EXE, Svc::Absent, &[]);
        install(&mut env, sid).unwrap();
        assert_eq!(env.calls, ["state", "create", "set_users", "start", "wait"]);
    }
}
