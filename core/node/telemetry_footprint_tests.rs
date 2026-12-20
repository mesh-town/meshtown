use super::kib;

const BLOCK_MIB: usize = 64;

#[test]
fn footprint_grows_with_touched_memory() {
    let (before, _) = kib();
    assert!(before > 0, "the footprint of a running process is not zero");
    let block = vec![1u8; BLOCK_MIB * 1024 * 1024];
    let (after, peak) = kib();
    std::hint::black_box(&block);
    // A wrong field offset would give a number that does not follow the allocation.
    let grew_mib = after.saturating_sub(before) / 1024;
    assert!(
        grew_mib >= (BLOCK_MIB as u64) * 3 / 4,
        "grew {grew_mib} MiB for a {BLOCK_MIB} MiB block"
    );
    assert!(
        grew_mib <= (BLOCK_MIB as u64) * 4,
        "grew {grew_mib} MiB for a {BLOCK_MIB} MiB block"
    );
    assert!(
        peak >= after,
        "peak {peak} KiB is below the current {after} KiB"
    );
}

#[test]
fn layout_matches_revision_three() {
    // `TASK_VM_INFO_REV3_COUNT` in `<mach/task_info.h>` is 84 words of 32 bits.
    assert_eq!(std::mem::size_of::<super::TaskVmInfo>(), 84 * 4);
}
