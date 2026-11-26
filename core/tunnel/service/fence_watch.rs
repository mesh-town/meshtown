//! The protection that stands and the scanner that looks, once a second, for programs of the list that started
//! after it was armed. The filters themselves are in `fence_sys`.

#![cfg(windows)]

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::ProcessStatus::EnumProcesses;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};

use super::fence::{block_paths, rules, tun_address, Record};
use super::fence_sys::Engine;
use super::hold::Hold;
use crate::tunnel::apps::AppList;

const SCAN_EVERY: Duration = Duration::from_secs(1);

/// The filters in the engine and the ids to take them out again.
struct Fence {
    engine: Engine,
    ids: Vec<u64>,
}

struct State {
    /// None once the protection is lifted.
    fence: Option<Fence>,
    hold: Hold,
    own_exe: String,
}

/// The protection that stands, and the scanner that looks for programs of the list while it does.
pub(super) struct Armed {
    state: Arc<Mutex<State>>,
    /// Dropped with the protection: the scanner sees the channel close and ends.
    _stop: mpsc::Sender<()>,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

impl Armed {
    pub(super) fn start(hold: &Hold, record: Record) -> anyhow::Result<Self> {
        let own_exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned())?;
        let engine = Engine::open()?;
        let ids = engine.replace(&[], &rules(hold, &own_exe, tun_address()))?;
        let fence = Some(Fence { engine, ids });
        let state = Arc::new(Mutex::new(State {
            fence,
            hold: hold.clone(),
            own_exe,
        }));
        let (stop, ticks) = mpsc::channel();
        let shared = state.clone();
        std::thread::spawn(move || scan_loop(&shared, &ticks, &record));
        Ok(Self { state, _stop: stop })
    }

    /// The protection for `hold` in place of the one that stands, in one transaction.
    pub(super) fn set(&self, hold: &Hold) -> anyhow::Result<()> {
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

fn scan_loop(state: &Mutex<State>, ticks: &mpsc::Receiver<()>, record: &Record) {
    while let Err(RecvTimeoutError::Timeout) = ticks.recv_timeout(SCAN_EVERY) {
        scan_once(state, record);
    }
}

/// One look at the running programs: the ones the list picks and the protection has not met get a filter.
fn scan_once(state: &Mutex<State>, record: &Record) {
    let (hold, own_exe) = {
        let state = lock(state);
        (state.hold.clone(), state.own_exe.clone())
    };
    if hold.apps.is_empty() {
        return;
    }
    let list = AppList::parse(&hold.apps.join("\n"));
    let known: Vec<String> = hold.apps.iter().chain(&hold.paths).cloned().collect();
    let found = super::scan::fresh(&list, &own_exe, &running_images(), &known);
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

/// The full paths of the executables of the running processes that can be opened.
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
    pids.into_iter().filter_map(image_of).collect()
}

fn image_of(pid: u32) -> Option<String> {
    // SAFETY: the handle is checked and closed; the buffer is as long as the size we pass.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// The protection that stands now, if any.
static ARMED: Mutex<Option<Armed>> = Mutex::new(None);

/// Arms the protection for `hold`, or changes the one that stands.
pub(super) fn arm(hold: &Hold, record: Record) -> anyhow::Result<()> {
    let mut slot = ARMED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(armed) = slot.as_ref() {
        return armed.set(hold);
    }
    *slot = Some(Armed::start(hold, record)?);
    Ok(())
}

/// Lifts the protection: `erase` wipes the record under the lock the scanner writes it under, so the scanner
/// cannot write it back; then the engine is closed and the system removes the filters. When `erase` fails the
/// protection stays and the error goes up.
pub(super) fn lift(erase: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<()> {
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
