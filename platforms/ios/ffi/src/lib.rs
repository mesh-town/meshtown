//! C interface of the node for the iOS app: start, stop and the version string.
//! Return codes are listed in `include/meshtown.h`. Every function catches panics.
//!
//! - `log` — the node journal file `node.log`
//! - `runner` — the node thread: a tokio runtime that runs `embed::run`

use std::ffi::{c_char, CStr};
use std::panic::catch_unwind;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

mod log;
mod runner;

use runner::Running;

const OK: i32 = 0;
const ALREADY_RUNNING: i32 = -1;
const BAD_PATH: i32 = -2;
const PANIC: i32 = -4;
const STOP_TIMEOUT: i32 = -5;

const START_WAIT: Duration = Duration::from_secs(15);
const STOP_WAIT: Duration = Duration::from_secs(3);

/// The one node of the process.
static STATE: Mutex<Option<Running>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<Running>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The settings file path from the C string; `None` when it is NULL, not UTF-8, or its folder is missing.
fn config_path(raw: *const c_char) -> Option<PathBuf> {
    if raw.is_null() {
        return None;
    }
    // SAFETY: the caller passes a NUL-terminated string that stays valid during this call.
    let text = unsafe { CStr::from_ptr(raw) }.to_str().ok()?;
    let path = PathBuf::from(text);
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
    dir.is_none_or(|d| d.is_dir()).then_some(path)
}

fn start(raw: *const c_char) -> i32 {
    let Some(path) = config_path(raw) else {
        return BAD_PATH;
    };
    let mut slot = state();
    if let Some(old) = slot.take_if(|r| r.is_done()) {
        old.join();
    }
    if slot.is_some() {
        return ALREADY_RUNNING;
    }
    // The node must not read the town key or the invite from the process environment.
    std::env::remove_var("MESHTOWN_KEY");
    std::env::remove_var("MESHTOWN_INVITE");
    log::redirect(&path);
    let mut running = Running::spawn(path);
    let code = running.wait_ready(START_WAIT);
    if code == OK {
        *slot = Some(running);
        return OK;
    }
    running.request_stop();
    if running.wait_done(STOP_WAIT) {
        running.join();
    } else {
        *slot = Some(running);
    }
    code
}

fn stop() -> i32 {
    let mut slot = state();
    let Some(running) = slot.as_mut() else {
        return OK;
    };
    running.request_stop();
    if !running.wait_done(STOP_WAIT) {
        return STOP_TIMEOUT;
    }
    if let Some(done) = slot.take() {
        done.join();
    }
    OK
}

/// Starts the node with the settings file `config_path`; see `meshtown.h` for the codes.
#[no_mangle]
pub extern "C" fn meshtown_start(config_path: *const c_char) -> i32 {
    catch_unwind(|| start(config_path)).unwrap_or(PANIC)
}

/// Stops the node; waits up to 3 seconds.
#[no_mangle]
pub extern "C" fn meshtown_stop() -> i32 {
    catch_unwind(stop).unwrap_or(PANIC)
}

/// The version of the core as a static NUL-terminated string.
#[no_mangle]
pub extern "C" fn meshtown_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
