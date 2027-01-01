use std::collections::HashSet;
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::{Owner, Run, Runner, Sessions, Up};
use crate::tunnel::apps::{self, AppList, LiveList};
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::proto::{BUSY, CLOSING, NOT_OWNER};

const START: &str = "start {\"socks\":1080,\"apps\":[]}";
const HELD: &str = "start {\"socks\":1080,\"apps\":[],\"hold\":true}";

/// What the fake runner was asked, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Call {
    Hold(Option<Hold>),
    Save(Hold),
    Run,
}

struct Alive(u32, Arc<Mutex<HashSet<u32>>>);

impl Owner for Alive {
    fn alive(&self) -> bool {
        self.1.lock().unwrap().contains(&self.0)
    }
}

/// A runner that is up at once and ends when it is stopped; `fail` makes the next run end with an error.
#[derive(Clone, Default)]
struct Fake {
    live: Arc<Mutex<HashSet<u32>>>,
    runs: Arc<AtomicUsize>,
    ends: Arc<AtomicUsize>,
    fail: Arc<Mutex<Option<&'static str>>>,
    /// Pids whose process cannot be opened.
    closed: Arc<Mutex<HashSet<u32>>>,
    /// The interface `refresh` finds; none — the previous one.
    found: Arc<Mutex<Option<String>>>,
    calls: Arc<Mutex<Vec<Call>>>,
    /// The record of the protection.
    saved: Arc<Mutex<Option<Hold>>>,
    /// What `closing` answered once each run was told to stop.
    closing: Arc<Mutex<Vec<bool>>>,
    /// How many of the next `hold` calls are refused.
    refuse: Arc<AtomicUsize>,
    /// Whether `save_hold` fails.
    refuse_save: Arc<AtomicBool>,
    /// The list of each run, as the service gave it.
    lists: Arc<Mutex<Vec<LiveList>>>,
    /// The list of the last run in the moment of each `save_hold`.
    list_at_save: Arc<Mutex<Vec<AppList>>>,
}

impl Runner for Fake {
    type Owner = Alive;

    fn owner(&self, pid: u32) -> Option<Alive> {
        if self.closed.lock().unwrap().contains(&pid) {
            return None;
        }
        Some(Alive(pid, self.live.clone()))
    }

    fn run(
        &self,
        run: Run,
        stop: CancellationToken,
        up: Up,
    ) -> impl Future<Output = anyhow::Result<()>> + Send {
        let (runs, ends, fail) = (self.runs.clone(), self.ends.clone(), self.fail.clone());
        let closing = self.closing.clone();
        self.calls.lock().unwrap().push(Call::Run);
        self.lists.lock().unwrap().push(run.apps.clone());
        async move {
            runs.fetch_add(1, Ordering::SeqCst);
            if let Some(why) = fail.lock().unwrap().take() {
                return Err(anyhow::anyhow!(why));
            }
            up.ready("Ethernet".to_string());
            stop.cancelled().await;
            closing.lock().unwrap().push(up.closing());
            tokio::time::sleep(Duration::from_millis(20)).await;
            ends.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    async fn refresh(&self, previous: String) -> String {
        self.found.lock().unwrap().clone().unwrap_or(previous)
    }

    fn hold(&self, hold: Option<&Hold>) -> anyhow::Result<()> {
        self.calls.lock().unwrap().push(Call::Hold(hold.cloned()));
        let left = self.refuse.load(Ordering::SeqCst);
        let refused = left > 0
            && self
                .refuse
                .compare_exchange(left, left - 1, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok();
        anyhow::ensure!(!refused, "the engine is not ready");
        *self.saved.lock().unwrap() = hold.cloned();
        Ok(())
    }

    fn save_hold(&self, hold: &Hold) -> anyhow::Result<()> {
        self.calls.lock().unwrap().push(Call::Save(hold.clone()));
        if let Some(list) = self.lists.lock().unwrap().last() {
            self.list_at_save.lock().unwrap().push(apps::snapshot(list));
        }
        anyhow::ensure!(
            !self.refuse_save.load(Ordering::SeqCst),
            "the record is locked"
        );
        *self.saved.lock().unwrap() = Some(hold.clone());
        Ok(())
    }

    fn saved_hold(&self) -> Option<Hold> {
        self.saved.lock().unwrap().clone()
    }
}

impl Fake {
    fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    /// The `hold` calls only.
    fn holds(&self) -> Vec<Option<Hold>> {
        let hold = |call: Call| match call {
            Call::Hold(h) => Some(h),
            Call::Save(_) | Call::Run => None,
        };
        self.calls().into_iter().filter_map(hold).collect()
    }

    /// The `save_hold` calls only.
    fn saves(&self) -> Vec<Hold> {
        let save = |call: Call| match call {
            Call::Save(h) => Some(h),
            Call::Hold(_) | Call::Run => None,
        };
        self.calls().into_iter().filter_map(save).collect()
    }
}

fn sessions(pids: &[u32]) -> (Sessions<Fake>, Fake) {
    let fake = Fake::default();
    fake.live.lock().unwrap().extend(pids.iter().copied());
    let period = Duration::from_millis(10);
    (Sessions::with_period(fake.clone(), period), fake)
}

fn field(answer: &str, name: &str) -> String {
    let json: serde_json::Value = serde_json::from_str(answer).expect("a JSON answer");
    json[name].as_str().unwrap_or_default().to_string()
}

async fn until(what: &str, check: impl Fn() -> bool) {
    for _ in 0..200 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{what}");
}

/// The status answer once the session is in `state`.
async fn until_state(s: &Sessions<Fake>, state: &str) -> String {
    for _ in 0..200 {
        let answer = s.handle(0, "status").await;
        if field(&answer, "state") == state {
            return answer;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the session did not get to {state}");
}

#[tokio::test]
async fn running_tunnel_makes_start_busy() {
    let (s, fake) = sessions(&[10, 20]);
    assert_eq!(field(&s.handle(10, START).await, "state"), "starting");
    assert_eq!(field(&s.handle(20, START).await, "error"), BUSY);
    assert_eq!(field(&s.handle(10, START).await, "error"), BUSY);
    until("running", || fake.runs.load(Ordering::SeqCst) == 1).await;
    assert_eq!(fake.runs.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn dead_owner_gives_way() {
    let (s, fake) = sessions(&[10, 20]);
    s.handle(10, START).await;
    fake.live.lock().unwrap().remove(&10);
    assert_eq!(field(&s.handle(20, START).await, "state"), "starting");
    assert_eq!(fake.ends.load(Ordering::SeqCst), 1);
    until("second run", || fake.runs.load(Ordering::SeqCst) == 2).await;
    assert_eq!(field(&s.handle(20, "stop").await, "state"), "off");
}

#[tokio::test]
async fn stranger_cannot_stop_or_reload() {
    let (s, fake) = sessions(&[10, 20]);
    s.handle(10, START).await;
    assert_eq!(field(&s.handle(20, "stop").await, "error"), NOT_OWNER);
    assert_eq!(field(&s.handle(20, "reload").await, "error"), NOT_OWNER);
    assert_eq!(fake.ends.load(Ordering::SeqCst), 0);
    let status = until_state(&s, "running").await;
    assert_eq!(field(&status, "iface"), "Ethernet");
}

#[tokio::test]
async fn owner_death_and_stop_tear_down() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, START).await;
    assert_eq!(field(&s.handle(10, "stop").await, "state"), "off");
    assert_eq!(fake.ends.load(Ordering::SeqCst), 1);
    s.handle(10, START).await;
    fake.live.lock().unwrap().remove(&10);
    until("teardown", || fake.ends.load(Ordering::SeqCst) == 2).await;
    until_state(&s, "off").await;
}

/// Collects what `tracing` writes on this thread until the guard is dropped.
#[derive(Clone, Default)]
struct Written(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Written {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Written {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

fn capture() -> (Written, tracing::subscriber::DefaultGuard) {
    let out = Written::default();
    let to = out.clone();
    let log = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || to.clone())
        .finish();
    (out, tracing::subscriber::set_default(log))
}

#[tokio::test]
async fn failed_run_is_logged_with_its_reason() {
    let (log, _guard) = capture();
    let (s, fake) = sessions(&[10]);
    *fake.fail.lock().unwrap() = Some("boom");
    s.handle(10, START).await;
    until_state(&s, "failed").await;
    assert!(log
        .text()
        .contains("the tunnel run ended with an error: boom"));
}

#[tokio::test]
async fn refused_reload_logs_the_owner() {
    let (log, _guard) = capture();
    let (s, _fake) = sessions(&[1111, 2222]);
    s.handle(1111, START).await;
    assert_eq!(field(&s.handle(2222, "reload").await, "error"), NOT_OWNER);
    let text = log.text();
    assert!(text.contains("1111") && text.contains("2222"), "{text}");
}

#[tokio::test]
async fn failed_run_reports_reason() {
    let (s, fake) = sessions(&[10]);
    *fake.fail.lock().unwrap() = Some("x");
    s.handle(10, START).await;
    let status = until_state(&s, "failed").await;
    assert_eq!(field(&status, "reason"), "x");
    assert_eq!(field(&s.handle(10, START).await, "state"), "starting");
    until("second run", || fake.runs.load(Ordering::SeqCst) == 2).await;
}

#[tokio::test]
async fn unopenable_client_cannot_start() {
    let (s, fake) = sessions(&[10, 30]);
    fake.closed.lock().unwrap().insert(30);
    let said = field(&s.handle(30, START).await, "error");
    assert_eq!(said, "cannot open the process of the client");
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert_eq!(fake.runs.load(Ordering::SeqCst), 0);
    assert_eq!(field(&s.handle(0, "status").await, "state"), "off");
    assert_eq!(field(&s.handle(10, START).await, "state"), "starting");
}

#[tokio::test]
async fn stop_without_tunnel_is_off_for_anyone() {
    let (s, fake) = sessions(&[10]);
    assert_eq!(field(&s.handle(99, "stop").await, "state"), "off");
    *fake.fail.lock().unwrap() = Some("x");
    s.handle(10, START).await;
    until_state(&s, "failed").await;
    assert_eq!(field(&s.handle(99, "stop").await, "state"), "off");
    let status = s.handle(0, "status").await;
    assert_eq!(field(&status, "state"), "off");
    assert_eq!(field(&status, "reason"), "");
}

#[tokio::test]
async fn owner_reload_refreshes_iface() {
    let (s, fake) = sessions(&[10, 20]);
    *fake.found.lock().unwrap() = Some("Wi-Fi".to_string());
    assert_eq!(field(&s.handle(99, "reload").await, "state"), "off");
    s.handle(10, START).await;
    until_state(&s, "running").await;
    assert_eq!(field(&s.handle(20, "reload").await, "error"), NOT_OWNER);
    let status = s.handle(0, "status").await;
    assert_eq!(field(&status, "iface"), "Ethernet");
    let reloaded = s.handle(10, "reload").await;
    assert_eq!(field(&reloaded, "iface"), "Wi-Fi");
}

#[tokio::test]
async fn start_after_shutdown_is_refused() {
    let (s, fake) = sessions(&[10, 20]);
    s.handle(10, START).await;
    until("running", || fake.runs.load(Ordering::SeqCst) == 1).await;
    s.shutdown().await;
    assert_eq!(fake.ends.load(Ordering::SeqCst), 1);
    let before = fake.holds().len();
    assert_eq!(field(&s.handle(20, START).await, "error"), CLOSING);
    assert_eq!(field(&s.handle(10, START).await, "error"), CLOSING);
    assert_eq!(fake.runs.load(Ordering::SeqCst), 1);
    assert_eq!(fake.holds().len(), before);
}

fn armed() -> Hold {
    Hold::default()
}

#[tokio::test]
async fn hold_armed_before_run() {
    let (s, fake) = sessions(&[10]);
    assert_eq!(field(&s.handle(10, HELD).await, "state"), "starting");
    until("run", || fake.runs.load(Ordering::SeqCst) == 1).await;
    assert_eq!(fake.calls(), vec![Call::Hold(Some(armed())), Call::Run]);
}

#[tokio::test]
async fn arm_failure_refuses_start() {
    let (s, fake) = sessions(&[10]);
    fake.refuse.store(1, Ordering::SeqCst);
    let said = field(&s.handle(10, HELD).await, "error");
    assert_eq!(
        said,
        "cannot keep the VPN apps offline: the engine is not ready"
    );
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert_eq!(fake.runs.load(Ordering::SeqCst), 0);
    assert_eq!(field(&s.handle(0, "status").await, "state"), "off");
}

#[tokio::test]
async fn owner_death_run_failure_and_shutdown_keep_hold() {
    let (s, fake) = sessions(&[10, 20]);
    s.handle(10, HELD).await;
    until_state(&s, "running").await;
    fake.live.lock().unwrap().remove(&10);
    until("teardown", || fake.ends.load(Ordering::SeqCst) == 1).await;
    *fake.fail.lock().unwrap() = Some("x");
    s.handle(20, HELD).await;
    until_state(&s, "failed").await;
    s.handle(20, HELD).await;
    until_state(&s, "running").await;
    s.shutdown().await;
    assert!(!fake.holds().contains(&None));
}

#[tokio::test]
async fn stop_keeps_hold_when_owner_stops() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, HELD).await;
    assert_eq!(field(&s.handle(10, "stop").await, "state"), "off");
    assert!(!fake.holds().contains(&None));
}

#[tokio::test]
async fn stop_without_tunnel_keeps_hold() {
    let (s, fake) = sessions(&[10]);
    assert_eq!(field(&s.handle(99, "stop").await, "state"), "off");
    assert!(fake.holds().is_empty());
}

#[tokio::test]
async fn start_without_hold_clears() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, START).await;
    until("run", || fake.runs.load(Ordering::SeqCst) == 1).await;
    assert_eq!(fake.calls(), vec![Call::Hold(None), Call::Run]);
}

#[tokio::test]
async fn release_clears_hold_when_idle_or_owner_dead() {
    let (s, fake) = sessions(&[10, 20]);
    assert!(field(&s.handle(99, "release").await, "error").is_empty());
    assert_eq!(fake.holds(), vec![None]);
    s.handle(10, HELD).await;
    fake.live.lock().unwrap().remove(&10);
    assert!(field(&s.handle(20, "release").await, "error").is_empty());
    assert_eq!(fake.holds().last(), Some(&None));
}

#[tokio::test]
async fn release_by_non_owner_while_owner_alive_is_not_owner() {
    let (s, fake) = sessions(&[10, 20]);
    s.handle(10, HELD).await;
    let before = fake.holds().len();
    assert_eq!(field(&s.handle(20, "release").await, "error"), NOT_OWNER);
    assert_eq!(fake.holds().len(), before);
}

#[tokio::test]
async fn release_by_owner_keeps_tunnel() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, HELD).await;
    until_state(&s, "running").await;
    assert_eq!(field(&s.handle(10, "release").await, "state"), "running");
    assert_eq!(fake.holds().last(), Some(&None));
    assert_eq!(fake.ends.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn stranger_keeps_hold() {
    let (s, fake) = sessions(&[10, 20]);
    s.handle(10, HELD).await;
    let before = fake.holds().len();
    assert_eq!(field(&s.handle(20, "stop").await, "error"), NOT_OWNER);
    assert_eq!(field(&s.handle(20, HELD).await, "error"), BUSY);
    assert_eq!(field(&s.handle(20, START).await, "error"), BUSY);
    assert_eq!(fake.holds().len(), before);
}

#[tokio::test]
async fn start_keeps_matching_paths() {
    let (s, fake) = sessions(&[10]);
    let saved = Hold {
        apps: Vec::new(),
        paths: vec![r"c:\a\chrome.exe".to_string(), r"c:\a\tg.exe".to_string()],
    };
    *fake.saved.lock().unwrap() = Some(saved);
    let start = r#"start {"socks":1080,"apps":["chrome.exe"],"hold":true}"#;
    s.handle(10, start).await;
    let want = Hold {
        apps: vec!["chrome.exe".to_string()],
        paths: vec![r"c:\a\chrome.exe".to_string()],
    };
    assert_eq!(fake.holds(), vec![Some(want)]);
}

#[tokio::test]
async fn resume_arms_saved() {
    let (s, fake) = sessions(&[]);
    s.resume();
    assert!(fake.calls().is_empty());
    let saved = Hold {
        apps: vec!["a.exe".to_string()],
        paths: Vec::new(),
    };
    *fake.saved.lock().unwrap() = Some(saved.clone());
    s.resume();
    assert_eq!(fake.holds(), vec![Some(saved)]);
}

#[tokio::test]
async fn resume_retries_until_armed() {
    let (s, fake) = sessions(&[]);
    *fake.saved.lock().unwrap() = Some(armed());
    fake.refuse.store(2, Ordering::SeqCst);
    s.resume();
    until("three tries", || fake.holds().len() == 3).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(fake.holds().len(), 3);
}

#[path = "session_hold_tests.rs"]
mod hold;

#[path = "session_caller_tests.rs"]
mod caller;

#[tokio::test]
async fn closing_only_while_shutting_down() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, START).await;
    until("running", || fake.runs.load(Ordering::SeqCst) == 1).await;
    s.shutdown().await;
    assert_eq!(*fake.closing.lock().unwrap(), [true]);

    let (s, fake) = sessions(&[10]);
    s.handle(10, START).await;
    s.handle(10, "stop").await;
    assert_eq!(*fake.closing.lock().unwrap(), [false]);

    let (s, fake) = sessions(&[10]);
    s.handle(10, START).await;
    fake.live.lock().unwrap().remove(&10);
    until("teardown", || fake.ends.load(Ordering::SeqCst) == 1).await;
    assert_eq!(*fake.closing.lock().unwrap(), [false]);
}
