use super::command::{late_failure, pkexec_failure, run_outcome, ElevateError};

#[test]
fn pkexec_failure_codes() {
    assert!(matches!(
        pkexec_failure(Some(126)),
        Some(ElevateError::Refused)
    ));
    assert!(matches!(
        pkexec_failure(Some(127)),
        Some(ElevateError::NoAgent)
    ));
    for code in [Some(0), Some(1), None] {
        assert!(pkexec_failure(code).is_none(), "{code:?}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn cancel_kills_a_waiting_child() {
    use std::sync::{Arc, Mutex};
    let child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let child = Arc::new(Mutex::new(child));
    let watched = child.clone();
    let waiter = std::thread::spawn(move || super::linux::wait_child(&watched));
    std::thread::sleep(std::time::Duration::from_millis(200));
    super::linux::kill_child(&child).unwrap();
    let code = waiter.join().unwrap().unwrap();
    assert_eq!(code, None, "ended by a signal");
}

#[test]
fn signal_end_after_the_window_is_refusal() {
    assert!(matches!(
        late_failure(None, false),
        Some(ElevateError::Refused)
    ));
    assert!(late_failure(None, true).is_none(), "our own cancel");
    assert!(matches!(
        late_failure(Some(126), true),
        Some(ElevateError::Refused)
    ));
    assert!(late_failure(Some(0), false).is_none());
}

#[cfg(target_os = "linux")]
#[test]
fn pkexec_outlives_its_spawning_thread() {
    use super::command::Plan;
    let pid_file = std::env::temp_dir().join(format!("elevate-pid-{}", std::process::id()));
    let script = format!(
        "echo $$ > {}; exec setpriv --pdeathsig TERM sleep 30",
        pid_file.display()
    );
    let plan = Plan {
        program: "sh".into(),
        args: vec!["-c".into(), script],
    };
    let rt = tokio::runtime::Builder::new_multi_thread()
        .thread_keep_alive(std::time::Duration::from_millis(100))
        .enable_all()
        .build()
        .unwrap();
    let late = rt.block_on(async {
        crate::transport::net::task_label::spawn_blocking(move || {
            super::linux::spawn_plan(plan, false)
        })
        .await
        .unwrap()
        .unwrap()
    });
    std::thread::sleep(std::time::Duration::from_secs(1));
    let pid = std::fs::read_to_string(&pid_file).unwrap();
    let alive = std::path::Path::new("/proc").join(pid.trim()).exists();
    let cancelled = late.cancel();
    let _ = std::fs::remove_file(&pid_file);
    assert!(cancelled, "a live child of ours is ended");
    assert!(alive, "the child died with the thread that spawned it");
}

#[cfg(target_os = "linux")]
fn sleeper_plan(tag: &str) -> (super::command::Plan, std::path::PathBuf) {
    let pid_file = std::env::temp_dir().join(format!("elevate-{tag}-{}", std::process::id()));
    let script = format!("echo $$ > {}; exec sleep 30", pid_file.display());
    let plan = super::command::Plan {
        program: "sh".into(),
        args: vec!["-c".into(), script],
    };
    (plan, pid_file)
}

#[cfg(target_os = "linux")]
#[test]
fn late_signal_is_refusal_unless_cancelled() {
    use std::time::Duration;
    let (plan_a, file_a) = sleeper_plan("a");
    let (plan_b, file_b) = sleeper_plan("b");
    let a = std::thread::spawn(move || super::linux::spawn_plan(plan_a, false));
    let b = std::thread::spawn(move || super::linux::spawn_plan(plan_b, false));
    let (mut late_a, mut late_b) = (a.join().unwrap().unwrap(), b.join().unwrap().unwrap());
    let pid_a: i32 = std::fs::read_to_string(&file_a)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let _ = (std::fs::remove_file(&file_a), std::fs::remove_file(&file_b));
    // SAFETY: plain `kill` of this test's child process.
    unsafe { libc::kill(pid_a, libc::SIGTERM) };
    late_b.cancel();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let first = tokio::time::timeout(Duration::from_secs(1), late_a.refused()).await;
        assert!(matches!(first, Ok(ElevateError::Refused)), "A: {first:?}");
        let second = tokio::time::timeout(Duration::from_secs(1), late_b.refused()).await;
        assert!(second.is_err(), "B: our own cancel is not a refusal");
    });
}

#[cfg(target_os = "linux")]
#[test]
fn spawn_error_reaches_the_caller() {
    let plan = super::command::Plan {
        program: "/nonexistent/x".into(),
        args: vec![],
    };
    match super::linux::spawn_plan(plan, false) {
        Err(ElevateError::Os(e)) => assert_eq!(e.kind(), std::io::ErrorKind::NotFound),
        other => panic!("{:?}", other.map(|_| ())),
    }
}

#[test]
fn run_outcome_maps_codes() {
    assert!(run_outcome(Some(0), false).is_ok());
    assert!(run_outcome(Some(0), true).is_ok());
    assert!(matches!(
        run_outcome(Some(126), false),
        Err(ElevateError::Refused)
    ));
    assert!(matches!(
        run_outcome(Some(127), false),
        Err(ElevateError::NoAgent)
    ));
    assert!(matches!(
        run_outcome(None, false),
        Err(ElevateError::Refused)
    ));
    assert!(matches!(
        run_outcome(Some(1), false),
        Err(ElevateError::Os(_))
    ));
    // Root runs the program itself: 126 and 127 are then its own codes, not answers of `pkexec`.
    assert!(matches!(
        run_outcome(Some(126), true),
        Err(ElevateError::Os(_))
    ));
    assert!(matches!(
        run_outcome(Some(127), true),
        Err(ElevateError::Os(_))
    ));
}

/// Linux only: the plan is run to its end and the code is the answer.
#[cfg(target_os = "linux")]
#[test]
fn run_waits_and_maps_refusal() {
    let _serial = serial();
    use super::command::Plan;
    let sh = |code: i32| Plan {
        program: "sh".into(),
        args: vec!["-c".into(), format!("sleep 0.3; exit {code}")],
    };
    let began = std::time::Instant::now();
    assert!(super::linux::run_plan(sh(0), false).is_ok());
    assert!(
        began.elapsed() >= std::time::Duration::from_millis(300),
        "waited"
    );
    assert!(matches!(
        super::linux::run_plan(sh(126), false),
        Err(ElevateError::Refused)
    ));
    assert!(matches!(
        super::linux::run_plan(sh(127), false),
        Err(ElevateError::NotAccepted)
    ));
}

/// Linux only: the text of `pkexec` tells no agent from a wrong password.
#[cfg(target_os = "linux")]
#[test]
fn run_plan_127_reads_stderr() {
    let _serial = serial();
    use super::command::Plan;
    let sh = |script: &str| Plan {
        program: "sh".into(),
        args: vec!["-c".into(), script.into()],
    };
    let none = sh("echo \"No authentication agent found.\" >&2; exit 127");
    assert!(matches!(
        super::linux::run_plan(none, false),
        Err(ElevateError::NoAgent)
    ));
    assert!(matches!(
        super::linux::run_plan(sh("exit 127"), false),
        Err(ElevateError::NotAccepted)
    ));
}

#[cfg(target_os = "linux")]
#[test]
fn cancel_prompt_kills_waiting_pkexec() {
    let _serial = serial();
    use super::command::{ElevateError, Plan};
    let plan = Plan {
        program: "sh".into(),
        // `exec`: one process, as `pkexec` is; a child of `sh` would keep stderr open after the kill.
        args: vec!["-c".into(), "exec sleep 30".into()],
    };
    let runner = std::thread::spawn(move || super::linux::run_plan(plan, false));
    std::thread::sleep(std::time::Duration::from_millis(300));
    let start = std::time::Instant::now();
    assert!(super::linux::cancel_prompt());
    let result = runner.join().unwrap();
    assert!(matches!(result, Err(ElevateError::Refused)), "{result:?}");
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
}

#[cfg(target_os = "linux")]
#[test]
fn cancel_prompt_without_prompt_is_false() {
    let _serial = serial();
    assert!(!super::linux::cancel_prompt());
}

/// The slot of the waiting `pkexec` is one per process: the tests that use it run one at a time.
#[cfg(target_os = "linux")]
fn serial() -> std::sync::MutexGuard<'static, ()> {
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}
