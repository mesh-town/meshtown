//! The node thread: a tokio runtime that runs `embed::run` until the stop request.

use std::net::{SocketAddr, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tokio::sync::oneshot;

const OK: i32 = 0;
const START_FAILED: i32 = -3;
const PANIC: i32 = -4;

/// Live tasks of the runtime before and after a run; the test `no_tasks_left_after_stop` reads them.
#[cfg(test)]
pub static TASKS: [std::sync::atomic::AtomicUsize; 2] = [
    std::sync::atomic::AtomicUsize::new(0),
    std::sync::atomic::AtomicUsize::new(0),
];

/// The node thread and what the caller needs to stop it.
pub struct Running {
    stop: Option<oneshot::Sender<()>>,
    thread: Option<JoinHandle<()>>,
    done: Arc<AtomicBool>,
    /// 0 while the node ran without an error; otherwise the code of the failure.
    outcome: Arc<AtomicI32>,
    port: u16,
}

impl Running {
    pub fn spawn(config: PathBuf) -> Running {
        let (tx, rx) = oneshot::channel::<()>();
        let done = Arc::new(AtomicBool::new(false));
        let outcome = Arc::new(AtomicI32::new(OK));
        let port = page_port(&config);
        let (d, o) = (done.clone(), outcome.clone());
        let thread = std::thread::Builder::new()
            .name("meshtown-node".into())
            .spawn(move || {
                let result = catch_unwind(AssertUnwindSafe(|| node_main(&config, rx)));
                o.store(result.unwrap_or(PANIC), Ordering::SeqCst);
                d.store(true, Ordering::SeqCst);
            })
            .ok();
        if thread.is_none() {
            outcome.store(START_FAILED, Ordering::SeqCst);
            done.store(true, Ordering::SeqCst);
        }
        Running {
            stop: Some(tx),
            thread,
            done,
            outcome,
            port,
        }
    }

    pub fn is_done(&self) -> bool {
        self.done.load(Ordering::SeqCst)
    }

    /// Waits until the page listens (0) or the node ended (its failure code); the failure code on time out.
    pub fn wait_ready(&self, limit: Duration) -> i32 {
        let end = Instant::now() + limit;
        let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
        while Instant::now() < end {
            if self.is_done() {
                return self.failure();
            }
            if TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok() {
                return OK;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        eprintln!("meshtown: the page did not come up in time");
        START_FAILED
    }

    fn failure(&self) -> i32 {
        match self.outcome.load(Ordering::SeqCst) {
            OK => START_FAILED,
            code => code,
        }
    }

    pub fn request_stop(&mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
    }

    pub fn wait_done(&self, limit: Duration) -> bool {
        let end = Instant::now() + limit;
        while !self.is_done() {
            if Instant::now() >= end {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }

    pub fn join(mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Runs the node on a new runtime; returns 0 or a failure code.
fn node_main(config: &Path, stop: oneshot::Receiver<()>) -> i32 {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build();
    let Ok(runtime) = runtime else {
        eprintln!("meshtown: the runtime did not start");
        return START_FAILED;
    };
    #[cfg(test)]
    let before = runtime.handle().metrics().num_alive_tasks();
    let result = runtime.block_on(meshtown_core::embed::run(config, async move {
        let _ = stop.await;
    }));
    #[cfg(test)]
    settle_tasks(runtime.handle(), before);
    match result {
        Ok(()) => OK,
        Err(e) => {
            eprintln!("meshtown: the node ended with an error: {e:#}");
            START_FAILED
        }
    }
}

/// Test only: gives the tasks of the node one second to end, then records the counts.
#[cfg(test)]
fn settle_tasks(handle: &tokio::runtime::Handle, before: usize) {
    let end = Instant::now() + Duration::from_secs(1);
    while handle.metrics().num_alive_tasks() > before && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    TASKS[0].store(before, Ordering::SeqCst);
    TASKS[1].store(handle.metrics().num_alive_tasks(), Ordering::SeqCst);
}

/// The page port from the settings file (`web.port`, with or without the `config` wrapper); 7777 by default.
fn page_port(config: &Path) -> u16 {
    let value: Option<serde_json::Value> = std::fs::read_to_string(config)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    let port = value.as_ref().and_then(|v| {
        let root = v.get("config").unwrap_or(v);
        root.get("web")?.get("port")?.as_u64()
    });
    port.and_then(|p| u16::try_from(p).ok()).unwrap_or(7777)
}
