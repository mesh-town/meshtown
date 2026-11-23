use super::{install, next_step, Env, Next, Svc};
use crate::cli::exit::{exit_code, UsageError};

const SID: &str = "S-1-5-21-1-2-3-1001";

/// An environment that records what was called.
struct Fake {
    exe: &'static str,
    svc: Svc,
    users: Vec<String>,
    calls: Vec<String>,
}

impl Fake {
    fn new(exe: &'static str, svc: Svc, users: &[&str]) -> Self {
        let users = users.iter().map(|u| u.to_string()).collect();
        Self {
            exe,
            svc,
            users,
            calls: Vec::new(),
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
        true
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
    fn restart(&mut self) -> anyhow::Result<()> {
        self.note("restart")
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

#[test]
fn known_user_on_running_service_is_not_restarted() {
    let table = [
        (Svc::Running, true, Next::Nothing),
        (Svc::Running, false, Next::Restart),
        (Svc::Stopped, true, Next::Start),
        (Svc::Stopped, false, Next::Start),
        (Svc::Absent, true, Next::Start),
        (Svc::Absent, false, Next::Start),
    ];
    for (svc, known, want) in table {
        assert_eq!(next_step(svc, known), want, "{svc:?} known={known}");
    }
    let exe = r"C:\Program Files\Mesh Town\meshtown.exe";
    let mut env = Fake::new(exe, Svc::Running, &[SID]);
    install(&mut env, SID).unwrap();
    assert_eq!(env.calls, ["state", "create", "wait"]);
    let mut env = Fake::new(exe, Svc::Running, &[]);
    install(&mut env, SID).unwrap();
    assert_eq!(
        env.calls,
        ["state", "create", "set_users", "restart", "wait"]
    );
}
