//! The node's memory guard: a separate OS thread `mem-guard` measures the process RSS once a second.
//!
//! Why: an exit node can grow by hundreds of MB in a minute and die of OOM, but the node prints `[status]`
//! only every 60 s and does not catch this. The guard is an OS thread, not a tokio task, so it keeps working when the
//! runtime is overloaded. Above threshold 1 it prints a `[guard]` summary (what holds the memory). Above
//! threshold 2 it prints the summary once and calls `exit(3)` before the computer starts to swap.
//! The `GuardHandle` handle lives in `ProcessServices` (one guard per process): `stop` ends the thread, the tick wait is interrupted at once.
//! The summary reads every live node's `Members` and `Checks` through `GuardSources`; between nodes there are none.
//! Links: `Members` (connections and paths), `Checks` (running checks), `telemetry::rss_kib`.

use portable_atomic::AtomicU64;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::{Condvar, Mutex};
use tokio::runtime::Handle;

use crate::node::alloc::heap_prof_state;
use crate::node::guard_sources::GuardSources;
use crate::node::output::say;

/// Measurement period.
const TICK: Duration = Duration::from_secs(1);
/// How often to repeat the summary while memory is above threshold 1.
const REPEAT: Duration = Duration::from_secs(10);
/// How long to wait for the summary before exiting.
const EXIT_WAIT: Duration = Duration::from_secs(2);
/// Step for a repeated heap profile dump, KiB of RSS since the previous dump.
const DUMP_STEP_KIB: u64 = 200 * 1024;
/// Exit code when threshold 2 is exceeded.
const EXIT_CODE: i32 = 3;

/// Thresholds in KiB; `0` — the threshold is off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MemoryLimitsKib {
    pub warn_kib: u64,
    pub exit_kib: u64,
}

impl MemoryLimitsKib {
    /// Thresholds from the settings in MiB.
    pub fn from_mib(warn_mib: u64, exit_mib: u64) -> MemoryLimitsKib {
        MemoryLimitsKib {
            warn_kib: warn_mib * 1024,
            exit_kib: exit_mib * 1024,
        }
    }
}

/// What to do given the measurement result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MemoryAction {
    Quiet,
    Report,
    Exit,
}

/// Decision for the current RSS. `prev_rss_kib` is the previous measurement (0 — none), `since_report` is how much
/// time has passed since the previous summary (`Duration::MAX` — no summaries yet). RSS `0` — no data.
pub(crate) fn decide_memory_action(
    rss_kib: u64,
    prev_rss_kib: u64,
    limits: MemoryLimitsKib,
    since_report: Duration,
) -> MemoryAction {
    if rss_kib == 0 {
        return MemoryAction::Quiet;
    }
    if limits.exit_kib > 0 && rss_kib >= limits.exit_kib {
        return MemoryAction::Exit;
    }
    let above = limits.warn_kib > 0 && rss_kib >= limits.warn_kib;
    let crossed = limits.warn_kib > 0 && prev_rss_kib < limits.warn_kib;
    match (above, crossed || since_report >= REPEAT) {
        (true, true) => MemoryAction::Report,
        _ => MemoryAction::Quiet,
    }
}

/// Whether a heap profile dump is needed: `last_dump_rss_kib` is the RSS of the previous dump (`0` — no dumps yet); the first
/// summary gets a dump, then one for every `DUMP_STEP_KIB` of growth since the previous.
pub(crate) fn dump_due(rss_kib: u64, last_dump_rss_kib: u64) -> bool {
    last_dump_rss_kib == 0 || rss_kib >= last_dump_rss_kib + DUMP_STEP_KIB
}

/// Dump path: `<directory>/heap-<unix-seconds>-<rss_mib>.prof`.
pub(crate) fn dump_path(dir: &std::path::Path, unix_secs: u64, rss_kib: u64) -> PathBuf {
    dir.join(format!("heap-{unix_secs}-{}.prof", rss_kib / 1024))
}

/// Summary header: memory, growth per second, runtime load, checks, connections.
pub(crate) fn header_text(
    rss_kib: u64,
    prev_rss_kib: u64,
    tasks: usize,
    workers: usize,
    checks: usize,
    conns: &str,
) -> String {
    let growth = rss_kib as i64 - prev_rss_kib as i64;
    format!("memory {rss_kib} KiB ({growth:+} KiB/s), runtime tasks {tasks}, runtime threads {workers}, checks {checks}, {conns}")
}

/// Exit line.
pub(crate) fn exit_text(rss_kib: u64, limits: MemoryLimitsKib) -> String {
    format!(
        "memory {rss_kib} KiB ≥ {} MiB — exit (code {EXIT_CODE})",
        limits.exit_kib / 1024
    )
}

/// Line instead of the summary when the previous one is still hanging (no locks: written from the guard thread).
pub(crate) fn stalled_text(rss_kib: u64, prev_rss_kib: u64, hanging_secs: u64) -> String {
    let growth = rss_kib as i64 - prev_rss_kib as i64;
    format!("memory {rss_kib} KiB ({growth:+} KiB/s), the previous summary didn't finish in {hanging_secs} s")
}

/// The stop flag of the guard thread and the condition variable its tick waits on.
///
/// The wait is a `parking_lot` one: some x86-32 emulators (iSH) lack the calls behind std sleep and the std wait with
/// a timeout (the sleep kills the process, the wait spins), but have the plain futex wait that `parking_lot` uses.
#[derive(Default)]
struct StopSignal {
    stopped: Mutex<bool>,
    changed: Condvar,
}

impl StopSignal {
    fn raise(&self) {
        *self.stopped.lock() = true;
        self.changed.notify_all();
    }
}

/// Shared by all copies of the handle: raises the signal when the last copy is dropped.
struct StopOnDrop(Arc<StopSignal>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.raise();
    }
}

/// Handle of the `mem-guard` thread: on `stop` the thread exits at once, without waiting for the tick to end.
#[derive(Clone)]
pub(crate) struct GuardHandle {
    stop: Arc<StopOnDrop>,
    /// Liveness token of the thread: while the thread is alive, `strong_count > 0`.
    #[cfg(test)]
    alive: std::sync::Weak<()>,
}

impl GuardHandle {
    /// Asks the thread to exit; repeating it and calling from a copy are harmless.
    pub(crate) fn stop(&self) {
        self.stop.0.raise();
    }

    /// The thread has already exited (tests only).
    #[cfg(test)]
    pub(crate) fn is_finished(&self) -> bool {
        self.alive.strong_count() == 0
    }
}

/// Receiving side of the stop: replaces `sleep(TICK)` in the thread loop.
struct Stopper(Arc<StopSignal>);

impl Stopper {
    /// Waits for a tick with one wake-up; `true` — keep measuring, `false` — a command came or all handles are
    /// dropped (the node was taken apart without `shutdown`, nobody left to guard).
    fn sleep_tick_unless_stopped(&self) -> bool {
        let mut stopped = self.0.stopped.lock();
        self.0
            .changed
            .wait_while_for(&mut stopped, |stopped| !*stopped, TICK);
        !*stopped
    }
}

/// Starts the `mem-guard` thread with a stop signal; `None` — the thread didn't start.
fn start_thread(run: impl FnOnce(Stopper) + Send + 'static) -> Option<GuardHandle> {
    let signal = Arc::new(StopSignal::default());
    let stopper = Stopper(signal.clone());
    let token = Arc::new(());
    #[cfg(test)]
    let alive = Arc::downgrade(&token);
    let body = move || {
        let _alive = token;
        run(stopper);
    };
    match std::thread::Builder::new()
        .name("mem-guard".into())
        .spawn(body)
    {
        Ok(_) => Some(GuardHandle {
            stop: Arc::new(StopOnDrop(signal)),
            #[cfg(test)]
            alive,
        }),
        Err(e) => {
            say("guard", format!("guard thread not started: {e}"));
            None
        }
    }
}

#[path = "guard_summary.rs"]
mod summary;
use summary::SummaryJob;
#[cfg(test)]
use summary::{peer_lines, print_summary};

#[path = "guard_watch.rs"]
mod watch_loop;
use watch_loop::watch;

/// Starts the `mem-guard` thread; both thresholds `0` — doesn't start it (`None`).
pub(crate) fn start_memory_guard(
    limits: MemoryLimitsKib,
    sources: GuardSources,
    handle: Handle,
    dump_dir: PathBuf,
) -> Option<GuardHandle> {
    if limits.warn_kib == 0 && limits.exit_kib == 0 {
        return None;
    }
    say("guard", format!("heap profile: {}", heap_prof_state()));
    let last_dump_rss_kib = Arc::new(AtomicU64::new(0));
    let sum = SummaryJob {
        sources,
        runtime: handle,
        is_summary_running: Arc::new(AtomicBool::new(false)),
        dump_dir,
        last_dump_rss_kib,
    };
    start_thread(move |stop| watch(limits, &sum, &stop))
}
#[cfg(test)]
#[path = "guard_tests.rs"]
mod tests;
