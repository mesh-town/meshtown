use std::collections::VecDeque;

use super::super::service::start_with;
use super::*;

const GOOD: (PipeOpen, ServiceState) = (PipeOpen::Open { server: 7 }, ServiceState::Running(7));
const ABSENT: (PipeOpen, ServiceState) = (PipeOpen::Missing, ServiceState::Absent);
const OLD: (PipeOpen, ServiceState) = (PipeOpen::Denied, ServiceState::Absent);
const FOREIGN: (PipeOpen, ServiceState) = (PipeOpen::Open { server: 1 }, ServiceState::Absent);

/// Looks by a queue; the last answer stays.
struct Looks(VecDeque<(PipeOpen, ServiceState)>);

impl Machine for Looks {
    fn look(&mut self) -> (PipeOpen, ServiceState) {
        match self.0.len() {
            1 => self.0[0],
            _ => self.0.pop_front().unwrap(),
        }
    }
    fn send(&mut self, _line: &str) -> Result<(), ElevateError> {
        panic!("the terminal sends nothing through the inner machine")
    }
    fn install(&mut self) -> Result<(), ElevateError> {
        panic!("the terminal installs by itself")
    }
    fn elapsed(&self) -> Duration {
        Duration::ZERO
    }
    fn pause(&mut self) {}
}

struct Fake {
    exe: &'static str,
    root: bool,
    terminal: bool,
    sudo: bool,
    folder: Option<&'static str>,
    unreadable: bool,
    code: Option<i32>,
    said: Vec<String>,
    runs: Vec<Plan>,
}

fn fake() -> Fake {
    Fake {
        exe: "/usr/bin/meshtown",
        root: false,
        terminal: true,
        sudo: true,
        folder: None,
        unreadable: false,
        code: Some(0),
        said: Vec::new(),
        runs: Vec::new(),
    }
}

impl Host for &mut Fake {
    fn exe(&self) -> io::Result<PathBuf> {
        Ok(PathBuf::from(self.exe))
    }
    fn uid(&self) -> u32 {
        1000
    }
    fn is_root(&self) -> bool {
        self.root
    }
    fn check_folder(&self) -> anyhow::Result<()> {
        if self.unreadable {
            let denied = io::Error::from(io::ErrorKind::PermissionDenied);
            return Err(anyhow::Error::new(denied).context("cannot check the folder"));
        }
        match self.folder {
            Some(why) => anyhow::bail!(why),
            None => Ok(()),
        }
    }
    fn has_terminal(&self) -> bool {
        self.terminal
    }
    fn find_sudo(&self) -> Option<PathBuf> {
        self.sudo.then(|| PathBuf::from("/usr/bin/sudo"))
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
    fn run(&mut self, plan: &Plan) -> io::Result<Option<i32>> {
        self.runs.push(Plan {
            program: plan.program.clone(),
            args: plan.args.clone(),
        });
        Ok(self.code)
    }
}

fn start(looks: Vec<(PipeOpen, ServiceState)>, host: &mut Fake) -> Result<(), ElevateError> {
    let mut machine = Terminal::new(Looks(looks.into()), host);
    start_with(&mut machine, "")
}

fn text(result: Result<(), ElevateError>) -> String {
    match result {
        Err(ElevateError::Os(e)) => e.to_string(),
        other => panic!("not an Os error: {other:?}"),
    }
}

#[test]
fn good_service_runs_no_sudo() {
    let mut host = fake();
    start(vec![GOOD], &mut host).unwrap();
    assert!(host.runs.is_empty() && host.said.is_empty());
}

#[test]
fn absent_service_installs_once() {
    let mut host = fake();
    start(vec![ABSENT, ABSENT, GOOD], &mut host).unwrap();
    assert_eq!(host.runs.len(), 1);
    let run = &host.runs[0];
    assert_eq!(run.program, PathBuf::from("/usr/bin/sudo"));
    let want = [
        "/usr/bin/meshtown",
        "tunnel-service",
        "install",
        "--user",
        "1000",
    ];
    assert_eq!(run.args, want);
    assert_eq!(host.said.len(), 1);
}

#[test]
fn old_service_installs() {
    let mut host = fake();
    start(vec![OLD, GOOD], &mut host).unwrap();
    assert_eq!(host.runs.len(), 1);
}

#[test]
fn foreign_socket_fails_without_sudo() {
    let mut host = fake();
    assert!(start(vec![FOREIGN], &mut host).is_err());
    assert!(host.runs.is_empty());
}

#[test]
fn no_sudo_prints_command() {
    let mut host = fake();
    host.sudo = false;
    let why = text(start(vec![ABSENT], &mut host));
    assert!(why.contains("sudo is not found"), "{why}");
    assert!(
        why.contains("/usr/bin/meshtown tunnel-service install --user 1000"),
        "{why}"
    );
    assert!(host.runs.is_empty());
}

#[test]
fn sudo_refusal_prints_command() {
    let mut host = fake();
    host.code = Some(1);
    let why = text(start(vec![ABSENT], &mut host));
    assert!(why.contains("sudo ended with code 1"), "{why}");
    assert!(why.contains("run this command as root"), "{why}");
}

#[test]
fn no_terminal_uses_n() {
    let mut host = fake();
    host.terminal = false;
    start(vec![ABSENT, GOOD], &mut host).unwrap();
    assert_eq!(host.runs[0].args[0], "-n");
    assert!(host.said[0].contains("sudo -n "), "{}", host.said[0]);
    let mut with = fake();
    start(vec![ABSENT, GOOD], &mut with).unwrap();
    assert_ne!(with.runs[0].args[0], "-n");
}

#[test]
fn root_needs_user() {
    let mut host = fake();
    host.root = true;
    let why = text(start(vec![ABSENT], &mut host));
    assert!(why.contains("as your user, without sudo"), "{why}");
    assert!(host.runs.is_empty());
}

#[test]
fn root_with_good_service_continues() {
    let mut host = fake();
    host.root = true;
    start(vec![GOOD], &mut host).unwrap();
    assert!(host.runs.is_empty());
}

#[test]
fn printed_command_quotes_path() {
    let mut host = fake();
    host.sudo = false;
    host.exe = "/opt/my dir/it's/meshtown";
    let why = text(start(vec![ABSENT], &mut host));
    assert!(
        why.contains("'/opt/my dir/it'\\''s/meshtown' tunnel-service"),
        "{why}"
    );
}

#[test]
fn an_open_folder_stops_before_sudo() {
    // With `sudo` and without it: neither runs nor names the command for root.
    for sudo in [true, false] {
        let mut host = fake();
        host.sudo = sudo;
        host.folder = Some("the folder is open");
        let failed = start(vec![ABSENT], &mut host).unwrap_err();
        assert!(
            matches!(&failed, ElevateError::NotInstalled(why) if why == "the folder is open"),
            "{failed:?}"
        );
        assert!(host.runs.is_empty() && host.said.is_empty());
    }
}

#[test]
fn a_folder_that_this_user_cannot_read_goes_to_sudo() {
    let mut host = fake();
    host.unreadable = true;
    start(vec![ABSENT, GOOD], &mut host).unwrap();
    assert_eq!(host.runs.len(), 1);
}
