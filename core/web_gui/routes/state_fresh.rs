//! Fresh snapshots after an idle page: the node collects its snapshot only while the page reads it, so the first
//! read after a pause sees an old one. `/api/state`, `/api/overview` and `/api/nets` wait a little for the collection
//! that read woke.

use std::time::Duration;

use super::super::SlotHandle;

/// A snapshot older than this is "old" (the node's collection pauses after as much idle time).
const STALE_AFTER_MS: u64 = 5_000;
/// How long the route waits for a fresh snapshot before it answers with what it has.
const WAIT_LIMIT: Duration = Duration::from_secs(2);
/// How often the age is asked again while waiting.
const POLL_EVERY: Duration = Duration::from_millis(100);

/// Waits for a fresh snapshot of one slot (see [`wait_for_fresh_snapshots`]).
pub(super) async fn wait_for_fresh_snapshot(slot: &SlotHandle) {
    wait_for_fresh_snapshots(std::slice::from_ref(slot)).await;
}

/// Reads the snapshot of every slot (which also wakes its collection); while one is old, asks again every 100 ms
/// for at most 2 s.
pub(super) async fn wait_for_fresh_snapshots(slots: &[SlotHandle]) {
    let deadline = tokio::time::Instant::now() + WAIT_LIMIT;
    while old_count(slots) > 0 && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(POLL_EVERY).await;
    }
}

/// The number of slots with an old snapshot. It reads every slot, so every old collection wakes.
fn old_count(slots: &[SlotHandle]) -> usize {
    slots
        .iter()
        .filter(|slot| slot.node.snapshot().snapshot_age_ms > STALE_AFTER_MS)
        .count()
}
