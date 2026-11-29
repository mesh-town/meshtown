//! When a process started, by its id. The state file records the helper's pid and start; a pid that is alive but
//! began after the file was written was reused by another process, so it is not the helper.

/// How much later than the recorded start the process may have begun (the file is written a little after the
/// process starts; the clocks are read in whole seconds).
const SLACK_SECS: u64 = 5;

/// Whether the live process `pid` can be the one that wrote a state file with `started` (Unix seconds). A start
/// time that cannot be read does not disprove it.
pub(crate) fn is_ours(pid: u32, started: u64) -> bool {
    match start_time(pid) {
        Some(began) => began <= started.saturating_add(SLACK_SECS),
        None => true,
    }
}

/// The process start as Unix seconds, `None` when it cannot be read.
#[cfg(target_os = "macos")]
pub(crate) fn start_time(pid: u32) -> Option<u64> {
    bsd_info(pid, false).map(|info| info.pbi_start_tvsec)
}

/// `SZOMB` from `sys/proc.h`: the process has exited and waits for its parent to collect it.
#[cfg(target_os = "macos")]
const SZOMB: u32 = 5;

/// Whether `pid` is a zombie. A process that cannot be read (gone, or not ours to inspect) is not reported as one.
#[cfg(target_os = "macos")]
pub(crate) fn is_zombie(pid: u32) -> bool {
    bsd_info(pid, true).is_some_and(|info| info.pbi_status == SZOMB)
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn is_zombie(_pid: u32) -> bool {
    false
}

/// The kernel's BSD info record of `pid`, `None` when it cannot be read. The kernel looks up zombies only when
/// asked to, so `with_zombies` decides whether an exited, uncollected process is found.
#[cfg(target_os = "macos")]
fn bsd_info(pid: u32, with_zombies: bool) -> Option<libc::proc_bsdinfo> {
    let pid = libc::c_int::try_from(pid).ok()?;
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    // SAFETY: an all-zero `proc_bsdinfo` is a valid value; the call writes at most `size` bytes into it.
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let got = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            u64::from(with_zombies),
            std::ptr::addr_of_mut!(info).cast(),
            size,
        )
    };
    (got == size).then_some(info)
}

#[cfg(target_os = "linux")]
pub(crate) fn start_time(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let ticks = linux_start_ticks(&stat)?;
    // SAFETY: `sysconf` only reads a system constant.
    let hz = u64::try_from(unsafe { libc::sysconf(libc::_SC_CLK_TCK) }).ok()?;
    let boot = boot_time()?;
    Some(boot + ticks / hz.max(1))
}

/// Field 22 of `/proc/<pid>/stat` (clock ticks since boot). The name in field 2 may hold spaces and
/// parentheses, so the fields are counted after its last closing parenthesis.
#[cfg(target_os = "linux")]
fn linux_start_ticks(stat: &str) -> Option<u64> {
    let rest = &stat[stat.rfind(')')? + 1..];
    // `rest` starts with field 3 (the state), so field 22 is the 20th.
    rest.split_whitespace().nth(19)?.parse().ok()
}

#[cfg(target_os = "linux")]
fn boot_time() -> Option<u64> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let line = stat.lines().find(|l| l.starts_with("btime "))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

#[cfg(windows)]
pub(crate) fn start_time(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    const UNIX_EPOCH_AS_FILETIME_SECS: u64 = 11_644_473_600;
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: the handle is checked and closed here; the times are written to locals.
    let ok = unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let ok = GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user);
        CloseHandle(handle);
        ok
    };
    let ticks = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
    (ok != 0).then(|| (ticks / 10_000_000).saturating_sub(UNIX_EPOCH_AS_FILETIME_SECS))
}

#[cfg(test)]
#[path = "proc_start_tests.rs"]
mod tests;
