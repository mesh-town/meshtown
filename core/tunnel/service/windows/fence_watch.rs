//! The protection that stands and the scanner that looks, once a second, for programs of the list that started
//! after it was armed. The filters themselves are in `fence_sys`.

#![cfg(windows)]

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::ProcessStatus::EnumProcesses;

use super::fence_sys::Engine;
use crate::tunnel::apps::owner::win_image::query;
use crate::tunnel::service::fence::{block_paths, rules, tun_address, Record};
use crate::tunnel::service::hold::Hold;

const SCAN_EVERY: Duration = Duration::from_secs(1);

/// The filters in the engine and the ids to take them out again.
struct Fence {
    engine: Engine,
    ids: Vec<u64>,
}

struct FenceWatchState {
    /// None once the protection is lifted.
    fence: Option<Fence>,
    hold: Hold,
    own_exe: String,
}

/// The protection that stands, and the scanner that looks for programs of the list while it does.
pub(in crate::tunnel::service) struct Armed {
    state: Arc<Mutex<FenceWatchState>>,
    /// Full paths of programs the tunnel met. Dropped with the protection: the scanner sees the channel close and ends.
    meet: mpsc::Sender<String>,
}

fn lock(state: &Mutex<FenceWatchState>) -> MutexGuard<'_, FenceWatchState> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

impl Armed {
    pub(in crate::tunnel::service) fn start(hold: &Hold, record: Record) -> anyhow::Result<Self> {
        let own_exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned())?;
        let engine = Engine::open()?;
        let ids = engine.replace(&[], &rules(hold, &own_exe, tun_address()))?;
        let fence = Some(Fence { engine, ids });
        let state = Arc::new(Mutex::new(FenceWatchState {
            fence,
            hold: hold.clone(),
            own_exe,
        }));
        let (meet, paths) = mpsc::channel();
        let shared = state.clone();
        std::thread::spawn(move || scan_loop(&shared, &paths, &record));
        Ok(Self { state, meet })
    }

    /// The protection for `hold` in place of the one that stands, in one transaction.
    pub(in crate::tunnel::service) fn set(&self, hold: &Hold) -> anyhow::Result<()> {
        let mut state = lock(&self.state);
        let new = rules(hold, &state.own_exe, tun_address());
        let fence = state
            .fence
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("the protection is lifted"))?;
        fence.ids = fence.engine.replace(&fence.ids, &new)?;
        state.hold = hold.clone();
        Ok(())
    }
}

impl Drop for Armed {
    fn drop(&mut self) {
        // Closes the engine now, the scanner may still hold the state for a moment.
        lock(&self.state).fence = None;
    }
}

/// Scans every `SCAN_EVERY`; a path the tunnel met is fenced at once and does not move the next scan.
fn scan_loop(state: &Mutex<FenceWatchState>, paths: &mpsc::Receiver<String>, record: &Record) {
    let mut due = Instant::now() + SCAN_EVERY;
    loop {
        match paths.recv_timeout(due.saturating_duration_since(Instant::now())) {
            Ok(path) => scan_once(state, record, &[path]),
            Err(RecvTimeoutError::Timeout) => {
                scan_once(state, record, &running_images());
                due = Instant::now() + SCAN_EVERY;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// One look at the running programs: the ones the list picks and the protection has not met get a filter.
fn scan_once(state: &Mutex<FenceWatchState>, record: &Record, images: &[String]) {
    let (hold, own_exe) = {
        let state = lock(state);
        (state.hold.clone(), state.own_exe.clone())
    };
    let found = crate::tunnel::service::scan::for_hold(&hold, &own_exe, images);
    if found.is_empty() {
        return;
    }
    let mut state = lock(state);
    let unchanged = state.hold == hold;
    let Some(fence) = state.fence.as_mut().filter(|_| unchanged) else {
        return;
    };
    let closed = close_each(fence, found);
    if closed.is_empty() {
        return;
    }
    state.hold.paths.extend(closed);
    if let Err(why) = record(&state.hold) {
        tracing::warn!("cannot record the protection: {why:#}");
    }
}

/// Fences the programs one by one; the paths whose filters stand (one that cannot be fenced is not "known").
fn close_each(fence: &mut Fence, found: Vec<String>) -> Vec<String> {
    let mut closed = Vec::new();
    for path in found {
        match fence
            .engine
            .replace(&[], &block_paths(std::slice::from_ref(&path)))
        {
            Ok(ids) if ids.is_empty() => {}
            Ok(ids) => {
                fence.ids.extend(ids);
                closed.push(path);
            }
            Err(why) => tracing::warn!("cannot fence a program that started: {why:#}"),
        }
    }
    closed
}

/// The full executable paths of the running processes that can be opened.
fn running_images() -> Vec<String> {
    let mut pids = vec![0u32; 8192];
    let mut bytes = 0u32;
    let size = (pids.len() * size_of::<u32>()) as u32;
    // SAFETY: the buffer is as long as the size in bytes that is passed; `bytes` is a valid out pointer.
    let ok = unsafe { EnumProcesses(pids.as_mut_ptr(), size, &mut bytes) };
    pids.truncate(if ok == 0 {
        0
    } else {
        bytes as usize / size_of::<u32>()
    });
    pids.into_iter().filter_map(query).collect()
}

/// The protection that stands now, if any.
static ARMED: Mutex<Option<Armed>> = Mutex::new(None);

/// Arms the protection for `hold`, or changes the one that stands.
pub(in crate::tunnel::service) fn arm(hold: &Hold, record: Record) -> anyhow::Result<()> {
    let mut slot = ARMED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(armed) = slot.as_ref() {
        return armed.set(hold);
    }
    *slot = Some(Armed::start(hold, record)?);
    Ok(())
}

/// The tunnel runs: the protection that stands beside it takes `hold` too.
pub(in crate::tunnel::service) fn follow(hold: &Hold, record: Record) -> anyhow::Result<()> {
    arm(hold, record)
}

/// Nothing to do: the filters stand for the whole run of the tunnel.
pub(in crate::tunnel::service) fn shut(_hold: &Hold) -> anyhow::Result<()> {
    Ok(())
}

/// A chosen program met the tunnel: the scanner fences its path now, if the protection stands.
/// `true` when the scanner got the path. The state lock is not taken here: `lift` holds `ARMED` and then the state.
pub(in crate::tunnel::service) fn meet(path: &str) -> bool {
    let slot = ARMED.lock().unwrap_or_else(|e| e.into_inner());
    slot.as_ref()
        .is_some_and(|armed| armed.meet.send(path.to_string()).is_ok())
}

/// Lifts the protection: `erase` wipes the record under the lock the scanner writes it under, so the scanner
/// cannot write it back; then the engine is closed and the system removes the filters. When `erase` fails the
/// protection stays and the error goes up.
pub(in crate::tunnel::service) fn lift(
    erase: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let mut slot = ARMED.lock().unwrap_or_else(|e| e.into_inner());
    let Some(armed) = slot.as_ref() else {
        return erase();
    };
    let mut state = lock(&armed.state);
    erase()?;
    state.fence = None;
    drop(state);
    *slot = None;
    Ok(())
}
