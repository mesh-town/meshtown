//! Memory footprint of the own process on Apple systems: `task_info(TASK_VM_INFO)`.
//!
//! iOS stops an app extension when this footprint goes above its limit, so on iOS it is the memory
//! number of the node. The `libc` crate has no `task_vm_info` type: the part that the code reads
//! is declared here, in the layout of `<mach/task_info.h>`.

/// The `TASK_VM_INFO` flavor of `task_info`.
const TASK_VM_INFO: u32 = 22;

/// The start of `task_vm_info` up to the end of revision 3. The kernel fills `ledger_phys_footprint_peak`
/// only when the buffer holds all of revision 3.
#[repr(C)]
#[derive(Default)]
// The kernel writes all fields; the code reads two of them.
#[allow(dead_code)]
struct TaskVmInfo {
    virtual_size: u64,
    region_count: i32,
    page_size: i32,
    /// From `resident_size` to `compressed_lifetime`: sixteen fields that the code does not read.
    unused: [u64; 16],
    phys_footprint: u64,
    min_address: u64,
    max_address: u64,
    ledger_phys_footprint_peak: i64,
    /// The other twenty ledger fields of revision 3.
    unused_ledgers: [i64; 20],
}

extern "C" {
    static mach_task_self_: u32;
    fn task_info(task: u32, flavor: u32, info: *mut i32, count: *mut u32) -> i32;
}

/// Current and peak footprint of the own process in KiB; `(0, 0)` when the system refuses.
pub(super) fn kib() -> (u64, u64) {
    let mut info = TaskVmInfo::default();
    let mut count = (std::mem::size_of::<TaskVmInfo>() / std::mem::size_of::<i32>()) as u32;
    // SAFETY: `info` is a writable buffer of `count` 32-bit words; the kernel writes at most `count` words.
    let status = unsafe {
        task_info(
            mach_task_self_,
            TASK_VM_INFO,
            &mut info as *mut TaskVmInfo as *mut i32,
            &mut count,
        )
    };
    if status != 0 {
        return (0, 0);
    }
    let peak = u64::try_from(info.ledger_phys_footprint_peak).unwrap_or(0);
    (info.phys_footprint / 1024, peak / 1024)
}

#[cfg(test)]
#[path = "telemetry_footprint_tests.rs"]
mod tests;
