//! Memory size of the machine and the defaults that follow from it.
//!
//! What it does: reads the total RAM once, picks the exit stream cap and the memory warning level
//! for small, middle and large machines.
//! What it doesn't do: it doesn't watch the memory of the process (see `telemetry` and `guard`).

// Most callers live in the node layer; the core without it keeps only the tier table.
#![cfg_attr(not(feature = "net-hyper"), allow(dead_code))]

/// Factory default of `node.memory_warn_mib`, MiB. On a machine with ≤512 MiB this exact value means "choose by machine memory".
pub const NODE_MEMORY_WARN_MIB_DEFAULT: u64 = 400;

/// Machines up to this size (KiB) get the small defaults.
const SMALL_RAM_KIB: u64 = 131_072;
/// Machines up to this size (KiB) get the middle defaults.
const MIDDLE_RAM_KIB: u64 = 524_288;

/// Defaults for one class of machines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MemoryDefaults {
    pub max_streams: u64,
    /// Cap on unacknowledged bytes per exit stream toward the client, KiB; 0 = none.
    pub stream_window_kib: u64,
    pub warn_mib: u64,
    /// The exit refuses new streams near the warning level.
    pub rss_guard: bool,
}

impl MemoryDefaults {
    pub(crate) const SMALL: MemoryDefaults = MemoryDefaults {
        max_streams: 20,
        stream_window_kib: 128,
        warn_mib: 24,
        rss_guard: true,
    };
    pub(crate) const MIDDLE: MemoryDefaults = MemoryDefaults {
        // With the memory guard on, it refuses first and the count only guards the open files.
        // With the guard off, see `auto_max_streams`.
        max_streams: 2000,
        stream_window_kib: 0,
        warn_mib: 64,
        rss_guard: true,
    };
    pub(crate) const LARGE: MemoryDefaults = MemoryDefaults {
        max_streams: 200,
        stream_window_kib: 0,
        warn_mib: NODE_MEMORY_WARN_MIB_DEFAULT,
        rss_guard: false,
    };
}

/// The automatic stream cap of a middle machine without the memory guard: the count alone bounds the memory.
const MIDDLE_UNGUARDED_STREAMS: u64 = 150;

/// The automatic exit stream cap, given the warning level of the exit memory guard (0 = guard off).
pub(crate) fn auto_max_streams(guard_warn_mib: u64, d: MemoryDefaults) -> u64 {
    if d == MemoryDefaults::MIDDLE && guard_warn_mib == 0 {
        return MIDDLE_UNGUARDED_STREAMS;
    }
    d.max_streams
}

/// Total RAM of the machine in KiB; `None` when unknown.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub(crate) fn machine_ram_kib() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    mem_total_kib(&text)
}

#[cfg(target_os = "macos")]
pub(crate) fn machine_ram_kib() -> Option<u64> {
    let mut bytes: u64 = 0;
    let mut len = std::mem::size_of::<u64>();
    let name = c"hw.memsize";
    // SAFETY: `name` is NUL-terminated; `bytes` and `len` describe a valid u64 buffer.
    let rc = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&mut bytes as *mut u64).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    (rc == 0 && bytes != 0).then_some(bytes / 1024)
}

#[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos")))]
pub(crate) fn machine_ram_kib() -> Option<u64> {
    None
}

/// The `MemTotal:` value of `/proc/meminfo` text, in KiB.
#[cfg(any(test, target_os = "linux", target_os = "android"))]
fn mem_total_kib(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find_map(|l| l.strip_prefix("MemTotal:"))?;
    let digits = line.split_whitespace().next()?;
    digits.parse().ok()
}

pub(crate) fn for_ram(ram_kib: Option<u64>) -> MemoryDefaults {
    match ram_kib {
        Some(kib) if kib <= SMALL_RAM_KIB => MemoryDefaults::SMALL,
        Some(kib) if kib <= MIDDLE_RAM_KIB => MemoryDefaults::MIDDLE,
        _ => MemoryDefaults::LARGE,
    }
}

/// The warning level in MiB for the watchdog: the factory value follows the machine.
pub(crate) fn effective_warn_mib(stored: u64, d: MemoryDefaults) -> u64 {
    if stored == NODE_MEMORY_WARN_MIB_DEFAULT {
        return d.warn_mib;
    }
    stored
}

/// The warning level in MiB for the exit memory guard; 0 when the guard is off.
pub(crate) fn rss_guard_warn_mib(stored: u64, d: MemoryDefaults) -> u64 {
    if d.rss_guard || stored != NODE_MEMORY_WARN_MIB_DEFAULT {
        return effective_warn_mib(stored, d);
    }
    0
}

/// Largest receive window of one stream under the automatic rule, KiB.
const AUTO_WINDOW_MAX_KIB: u64 = 4096;
/// The automatic budget is this part of the RAM.
const BUDGET_RAM_DIVISOR: u64 = 16;
/// Bounds of the automatic budget, MiB.
const BUDGET_MIN_MIB: u64 = 2;
const BUDGET_MAX_MIB: u64 = 8;

/// Receive side of the node's stream limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecvWindow {
    /// Cap on the receive window of one stream, bytes: how much unread data a peer may have in flight towards us.
    pub max_bytes: u32,
    /// Soft cap on the unread bytes of all streams together; `None` = the window stays fixed at `max_bytes`.
    pub budget_bytes: Option<u64>,
}

/// The receive window from the keys `node.recv_window_fixed_kib` and `node.recv_budget_mib`.
/// A fixed window gives no budget. Otherwise the window grows by itself up to 4 MiB
/// and the budget is the key value, or 1/16 of the RAM within 2…8 MiB (8 MiB when the RAM is unknown).
pub(crate) fn recv_window(fixed_kib: u64, budget_mib: u64, ram_kib: Option<u64>) -> RecvWindow {
    if fixed_kib > 0 {
        return RecvWindow {
            max_bytes: kib_to_bytes(fixed_kib),
            budget_bytes: None,
        };
    }
    RecvWindow {
        max_bytes: kib_to_bytes(AUTO_WINDOW_MAX_KIB),
        budget_bytes: Some(budget_mib_for(budget_mib, ram_kib) * 1024 * 1024),
    }
}

fn kib_to_bytes(kib: u64) -> u32 {
    u32::try_from(kib.saturating_mul(1024)).unwrap_or(u32::MAX)
}

fn budget_mib_for(key_mib: u64, ram_kib: Option<u64>) -> u64 {
    if key_mib > 0 {
        return key_mib;
    }
    match ram_kib {
        Some(kib) => (kib / 1024 / BUDGET_RAM_DIVISOR).clamp(BUDGET_MIN_MIB, BUDGET_MAX_MIB),
        None => BUDGET_MAX_MIB,
    }
}

/// The receive window in force for the process; `None` until the process settings are applied.
static RECV_WINDOW_IN_FORCE: std::sync::Mutex<Option<RecvWindow>> = std::sync::Mutex::new(None);

/// Records the receive window that transports brought up later will use; `None` clears the record.
pub(crate) fn set_recv_window_in_force(window: Option<RecvWindow>) {
    *RECV_WINDOW_IN_FORCE
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = window;
}

/// The receive window for a transport being brought up: the recorded one, else the automatic rule by machine memory.
pub(crate) fn recv_window_in_force() -> RecvWindow {
    let recorded = *RECV_WINDOW_IN_FORCE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    recorded.unwrap_or_else(|| recv_window(0, 0, machine_ram_kib()))
}

/// Serialises the tests that write or read the process-wide receive window; the guard recovers a poisoned lock.
#[cfg(test)]
pub(crate) fn recv_window_test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// The start-up log line with the machine memory and the effective limits.
pub(crate) fn memory_line(
    ram_kib: Option<u64>,
    max_streams: u64,
    warn_mib: u64,
    window: RecvWindow,
) -> String {
    let machine = match ram_kib {
        Some(kib) => format!("{} MiB", kib / 1024),
        None => "unknown".to_string(),
    };
    let max_kib = window.max_bytes / 1024;
    let recv = match window.budget_bytes {
        Some(b) => format!(
            "recv window auto to {max_kib} KiB, recv budget {} MiB",
            b / 1024 / 1024
        ),
        None => format!("recv window {max_kib} KiB fixed"),
    };
    format!("memory: machine {machine}, exit streams {max_streams}, warn {warn_mib} MiB, {recv}")
}

#[cfg(test)]
#[path = "machine_memory_tests.rs"]
mod tests;
