//! Raising the open-files limit at process start (unix only).
//!
//! What it does: raises the soft `RLIMIT_NOFILE` to `min(hard, CAP)` and returns the result as a log line; `report` writes it as a `[node]` line, and only `run`, `tray` and `embed::run` call it.
//! Why: an app launched from Finder or on a phone starts with a limit of 256, while NAT punching of the RANDOM class opens up to 256 UDP sockets.
//! What it does not do: it does not change the hard limit; a `setrlimit` failure is not a startup error, only a log line.

// `target_for` is pure logic for all OSes (the `fd_limit_tests.rs` tests run on Windows too), but only `mod unix`
// calls it, so outside unix it exists for the tests only. `CAP` is unix-only: the tests pass their own caps.
/// Target cap: on Apple systems above `OPEN_MAX` `setrlimit` answers `EINVAL` even with `hard = RLIM_INFINITY`.
#[cfg(target_vendor = "apple")]
const CAP: u64 = 10240;
#[cfg(all(unix, not(target_vendor = "apple")))]
const CAP: u64 = 65536;

/// New soft limit for `(soft, hard)`, or `None` if there is nothing to raise.
#[cfg(any(unix, test))]
fn target_for(soft: u64, hard: u64, cap: u64) -> Option<u64> {
    let target = hard.min(cap);
    (soft < target).then_some(target)
}

/// Raises the limit and returns the log line; prints nothing. `None` on non-unix or when there is nothing to raise.
pub fn raise() -> Option<String> {
    #[cfg(unix)]
    return unix::raise();
    #[cfg(not(unix))]
    None
}

/// Writes the line from `raise` as a `[node]` log entry (called by `run`, `tray` and `embed::run` only).
pub fn report(note: Option<String>) {
    if let Some(text) = note {
        crate::node::output::say("node", text);
    }
}

#[cfg(unix)]
mod unix {
    use super::{target_for, CAP};

    /// Reads the limit; `None` means it failed.
    fn current() -> Option<libc::rlimit> {
        let mut lim = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: `lim` is a valid pointer to a local struct.
        let rc = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) };
        (rc == 0).then_some(lim)
    }

    /// Raises the soft limit; returns a log line, or `None` if no change is needed.
    // `rlim_t` is `u32` on 32-bit targets and `u64` elsewhere, so the conversions are not always no-ops.
    #[allow(clippy::useless_conversion, clippy::unnecessary_cast)]
    pub fn raise() -> Option<String> {
        let mut lim = current()?;
        let soft = lim.rlim_cur;
        let target = target_for(soft.into(), lim.rlim_max.into(), CAP)?;
        lim.rlim_cur = target as libc::rlim_t;
        // SAFETY: `lim` is a valid pointer to a local struct.
        let rc = unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &lim) };
        Some(match rc {
            0 => format!("open files limit: {soft} → {target}"),
            _ => format!(
                "open files limit {soft} not raised: {}",
                std::io::Error::last_os_error()
            ),
        })
    }
}

#[cfg(test)]
#[path = "fd_limit_tests.rs"]
mod tests;
