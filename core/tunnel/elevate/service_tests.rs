use std::path::PathBuf;

use super::command::ElevateError;
use super::service::{next_step, request_for, PipeOpen, ServiceState, Step};
use crate::tunnel::args::{HelperArgs, RunSpec};

const PID: u32 = 4242;

#[test]
fn next_step_table() {
    use PipeOpen::{Busy, Denied, Missing, Open};
    use ServiceState::{Absent, Running, Starting, Stopped};
    let own = Open { server: PID };
    let table = [
        (own, Running(PID), false, Step::Send),
        // A server that is not the service: the request does not leave.
        (Open { server: 7 }, Running(PID), false, Step::Fail),
        (own, Stopped, false, Step::Fail),
        (own, Absent, false, Step::Fail),
        (own, Starting, false, Step::Wait),
        (Missing, Running(PID), false, Step::Wait),
        (Missing, Starting, false, Step::Wait),
        (Busy, Running(PID), false, Step::Wait),
        (Busy, Starting, true, Step::Wait),
        (Missing, Absent, false, Step::Install),
        (Missing, Stopped, false, Step::Install),
        (Missing, Absent, true, Step::Wait),
        (Missing, Stopped, true, Step::Wait),
        (Denied, Running(PID), false, Step::Install),
        (Denied, Absent, false, Step::Install),
        (Denied, Running(PID), true, Step::Wait),
        (Denied, Absent, true, Step::Wait),
    ];
    for (pipe, service, installed, want) in table {
        assert_eq!(
            next_step(pipe, service, installed),
            want,
            "{pipe:?} {service:?} {installed}"
        );
    }
}

fn run_args(apps: Option<PathBuf>) -> HelperArgs {
    HelperArgs::run(RunSpec {
        socks: 1080,
        parent: 1,
        state: PathBuf::from("state"),
        control: 2,
        token_file: PathBuf::from("token"),
        apps,
    })
}

#[test]
fn start_line_carries_apps() {
    let dir = std::env::temp_dir().join(format!("meshtown-service-apps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("tunnel.apps");
    std::fs::write(&file, "a.exe\nb.exe\n\n").unwrap();
    let line = request_for(&run_args(Some(file))).unwrap();
    assert!(line.starts_with("start "), "{line}");
    assert!(line.contains(r#""apps":["a.exe","b.exe"]"#), "{line}");
    assert!(line.contains(r#""socks":1080"#), "{line}");
    let none = request_for(&run_args(Some(dir.join("missing")))).unwrap();
    assert!(none.contains(r#""apps":[]"#), "{none}");
    let unset = request_for(&run_args(None)).unwrap();
    assert!(unset.contains(r#""apps":[]"#), "{unset}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn restore_is_refused_without_prompt() {
    let args = HelperArgs::restore(PathBuf::from("state"));
    assert!(matches!(request_for(&args), Err(ElevateError::Os(_))));
}
