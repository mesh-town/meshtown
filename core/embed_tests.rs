//! Tests of the embedded entry: the node page comes up, `stop` ends `run`, `run` can start again.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::oneshot;

use super::run;

/// A fresh directory with a settings file: the page on loopback at a free port, no network key.
fn node_dir(tag: &str) -> (PathBuf, u16) {
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("free port");
        l.local_addr().expect("address").port()
    };
    let dir = std::env::temp_dir().join(format!("mesh-embed-{tag}-{}-{port}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temporary directory");
    let text = format!(
        r#"{{"config":{{"version":1,"web":{{"access":"localhost","port":{port}}},"socks":{{"enabled":false}},"checks":{{"enabled":false}}}}}}"#
    );
    std::fs::write(dir.join("config.json"), text).expect("settings file");
    (dir, port)
}

/// `GET /api/state` with the token from the file; the status code, or `None` while the page is not up.
async fn state_code(dir: &Path, port: u16) -> Option<u16> {
    let token = std::fs::read_to_string(dir.join("web-token")).ok()?;
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .ok()?;
    let req = format!(
        "GET /api/state HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Meshtown-Token: {}\r\nConnection: close\r\n\r\n",
        token.trim()
    );
    s.write_all(req.as_bytes()).await.ok()?;
    let mut out = Vec::new();
    s.read_to_end(&mut out).await.ok()?;
    let text = String::from_utf8_lossy(&out);
    text.split_whitespace().nth(1)?.parse().ok()
}

async fn wait_state_ok(dir: &Path, port: u16) {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        if state_code(dir, port).await == Some(200) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the page did not answer 200 on /api/state");
}

/// Starts `run` in a task and returns the stop trigger and the task.
fn start(
    dir: &Path,
) -> (
    oneshot::Sender<()>,
    tokio::task::JoinHandle<anyhow::Result<()>>,
) {
    let (tx, rx) = oneshot::channel::<()>();
    let config = dir.join("config.json");
    let task = crate::node::output::spawn(async move {
        run(&config, async move {
            let _ = rx.await;
        })
        .await
    });
    (tx, task)
}

async fn stop_within_3s(
    tx: oneshot::Sender<()>,
    task: tokio::task::JoinHandle<anyhow::Result<()>>,
) {
    let _ = tx.send(());
    let res = tokio::time::timeout(Duration::from_secs(3), task)
        .await
        .expect("run returns within 3 s")
        .expect("run does not panic");
    res.expect("run returns Ok");
}

// One test at a time: the stop request and the node are per process.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn run_serves_state_and_stops() {
    let _g = ONE_AT_A_TIME.lock().await;
    let (dir, port) = node_dir("serve");
    let (tx, task) = start(&dir);
    wait_state_ok(&dir, port).await;
    assert!(dir.join("web-token").exists());
    stop_within_3s(tx, task).await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stop_before_page_is_up_ends_run() {
    let _g = ONE_AT_A_TIME.lock().await;
    let (dir, _port) = node_dir("early");
    let config = dir.join("config.json");
    let started = Instant::now();
    let task = crate::node::output::spawn(async move { run(&config, async {}).await });
    let res = tokio::time::timeout(Duration::from_secs(3), task)
        .await
        .expect("run returns within 3 s")
        .expect("run does not panic");
    res.expect("run returns Ok");
    assert!(started.elapsed() < Duration::from_secs(3));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn second_run_after_stop_starts_again() {
    let _g = ONE_AT_A_TIME.lock().await;
    for tag in ["again-1", "again-2"] {
        let (dir, port) = node_dir(tag);
        let (tx, task) = start(&dir);
        wait_state_ok(&dir, port).await;
        stop_within_3s(tx, task).await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn failed_start_leaves_no_stop_for_next_run() {
    let _g = ONE_AT_A_TIME.lock().await;
    let (dir, port) = node_dir("fail");
    // 1. The page port is taken: the start fails, and the old `stop` stays pending.
    let holder = std::net::TcpListener::bind(("127.0.0.1", port)).expect("hold the port");
    let (tx1, rx1) = oneshot::channel::<()>();
    let config = dir.join("config.json");
    let failed = tokio::time::timeout(Duration::from_secs(3), async {
        run(&config, async move {
            let _ = rx1.await;
        })
        .await
    })
    .await
    .expect("the failed start returns within 3 s");
    assert!(failed.is_err(), "a taken page port must fail the start");
    // 2. The port is free again: a new run in the same folder comes up.
    drop(holder);
    let (tx2, task2) = start(&dir);
    wait_state_ok(&dir, port).await;
    // 3. The old `stop` fires now and must not stop the new run.
    let _ = tx1.send(());
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(
        state_code(&dir, port).await,
        Some(200),
        "the old stop ended the new run"
    );
    // 4. Stop, then start and stop once more in the same folder on the same port.
    stop_within_3s(tx2, task2).await;
    let (tx3, task3) = start(&dir);
    wait_state_ok(&dir, port).await;
    stop_within_3s(tx3, task3).await;
    let _ = std::fs::remove_dir_all(&dir);
}

/// The soft and the hard open-files limit of this process.
#[cfg(unix)]
fn open_files() -> libc::rlimit {
    let mut lim = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `lim` is a valid pointer to a local struct.
    let rc = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) };
    assert_eq!(rc, 0, "getrlimit");
    lim
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn run_raises_the_open_files_limit() {
    let _g = ONE_AT_A_TIME.lock().await;
    // given: a soft limit just below every target, so that other tests of this process are not starved
    let mut lim = open_files();
    let low = lim.rlim_cur.min(10240).min(lim.rlim_max) - 1;
    lim.rlim_cur = low;
    // SAFETY: `lim` is a valid pointer to a local struct.
    let rc = unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &lim) };
    assert_eq!(rc, 0, "setrlimit");
    let (dir, _port) = node_dir("limit");
    // when
    let res = run(&dir.join("config.json"), async {}).await;
    // then
    res.expect("run returns Ok");
    assert!(open_files().rlim_cur > low, "the limit was not raised");
    let journal = format!("{:?}", crate::node::output::log_page(0, 100_000).lines);
    let line = format!("open files limit: {low} → ");
    assert!(journal.contains(&line), "no `{line}` in the journal");
    let _ = std::fs::remove_dir_all(&dir);
}
