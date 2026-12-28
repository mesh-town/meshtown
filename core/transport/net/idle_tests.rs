use super::*;
use tokio::time::{sleep, timeout};

const fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// Whether `due` ends within `limit`.
async fn due_within(keep: &mut Keepalive, limit: Duration) -> bool {
    timeout(limit, keep.due()).await.is_ok()
}

/// The senders of one link.
fn link(mode: LinkMode) -> (watch::Sender<LinkMode>, watch::Sender<u64>, IdleWatch) {
    let (mode, beat) = (watch::Sender::new(mode), watch::Sender::new(0));
    let watch = IdleWatch {
        mode: mode.subscribe(),
        beat: beat.subscribe(),
    };
    (mode, beat, watch)
}

#[tokio::test(start_paused = true)]
async fn set_reports_only_changes() {
    let switch = IdleSwitch::new();
    assert!(switch.set(true));
    assert!(!switch.set(true));
    assert!(switch.is_on());
    assert!(switch.set(false));
    assert!(!switch.set(false));
    assert!(!switch.is_on());
}

#[tokio::test(start_paused = true)]
async fn beat_ticks_at_once_then_every_20s() {
    let switch = IdleSwitch::new();
    let beat = switch.beat();
    switch.set(true);
    assert_eq!(*beat.borrow(), 1);
    sleep(secs(19)).await;
    assert_eq!(*beat.borrow(), 1);
    sleep(secs(2)).await;
    assert_eq!(*beat.borrow(), 2);
    sleep(secs(20)).await;
    assert_eq!(*beat.borrow(), 3);
}

#[tokio::test(start_paused = true)]
async fn missed_beats_give_one_beat() {
    let switch = IdleSwitch::new();
    let beat = switch.beat();
    switch.set(true);
    sleep(secs(1)).await;
    tokio::time::advance(secs(100)).await;
    sleep(secs(19)).await;
    assert_eq!(*beat.borrow(), 2, "a burst after a sleep of the process");
    sleep(secs(2)).await;
    assert_eq!(*beat.borrow(), 3, "the beat goes on");
}

#[tokio::test(start_paused = true)]
async fn beat_stops_after_idle_off() {
    let switch = IdleSwitch::new();
    let beat = switch.beat();
    switch.set(true);
    switch.set(false);
    sleep(secs(60)).await;
    assert_eq!(*beat.borrow(), 1);
}

#[tokio::test(start_paused = true)]
async fn quick_off_on_keeps_one_beat_task() {
    let switch = IdleSwitch::new();
    let beat = switch.beat();
    switch.set(true);
    switch.set(false);
    switch.set(true);
    let after_entry = *beat.borrow();
    sleep(secs(61)).await;
    assert_eq!(*beat.borrow() - after_entry, 3);
}

#[tokio::test(start_paused = true)]
async fn repeated_set_true_keeps_the_beat_phase() {
    let switch = IdleSwitch::new();
    let beat = switch.beat();
    switch.set(true);
    sleep(secs(10)).await;
    switch.set(true);
    assert_eq!(*beat.borrow(), 1);
    sleep(secs(11)).await;
    assert_eq!(*beat.borrow(), 2);
}

#[tokio::test(start_paused = true)]
async fn keepalive_idle_pings_once_at_entry_then_on_beat() {
    let (mode, beat, watch) = link(LinkMode::Normal);
    let mut keep = Keepalive::new(watch, secs(5));
    next_beat(&beat);
    mode.send_replace(LinkMode::IdleHere { peer_aware: false });
    assert!(due_within(&mut keep, Duration::ZERO).await);
    assert!(!due_within(&mut keep, secs(19)).await);
    next_beat(&beat);
    assert!(due_within(&mut keep, Duration::ZERO).await);
}

#[tokio::test(start_paused = true)]
async fn keepalive_back_to_normal_waits_a_full_period() {
    let (mode, _beat, watch) = link(LinkMode::IdleHere { peer_aware: false });
    let mut keep = Keepalive::new(watch, secs(5));
    assert!(!due_within(&mut keep, secs(12)).await);
    mode.send_replace(LinkMode::Normal);
    assert!(!due_within(&mut keep, secs(4)).await);
    assert!(due_within(&mut keep, secs(2)).await);
}

// A spinning `due` never lets the paused clock move, so a real clock in this thread limits the test.
#[test]
fn keepalive_survives_dead_senders() {
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .expect("a runtime");
        let due = runtime.block_on(async {
            let (mode, beat, watch) = link(LinkMode::IdleHere { peer_aware: false });
            let mut keep = Keepalive::new(watch, secs(5));
            drop((mode, beat));
            due_within(&mut keep, secs(60)).await
        });
        let _ = done.send(due);
    });
    assert_eq!(ended.recv_timeout(secs(10)), Ok(false));
}

#[test]
fn link_mode_table() {
    use LinkMode::{IdleHere, IdleThere, Normal, SleeperThere};
    let aware = IdleHere { peer_aware: true };
    let unaware = IdleHere { peer_aware: false };
    // idle_here, peer_aware, peer_idle, peer_sleeper
    let table = [
        (false, false, false, false, Normal),
        (false, false, false, true, SleeperThere),
        (false, false, true, false, IdleThere),
        (false, false, true, true, IdleThere),
        (false, true, false, false, Normal),
        (false, true, false, true, SleeperThere),
        (false, true, true, false, IdleThere),
        (false, true, true, true, IdleThere),
        (true, false, false, false, unaware),
        (true, false, false, true, unaware),
        (true, false, true, false, unaware),
        (true, false, true, true, unaware),
        (true, true, false, false, aware),
        (true, true, false, true, aware),
        (true, true, true, false, aware),
        (true, true, true, true, aware),
    ];
    for (idle_here, peer_aware, peer_idle, peer_sleeper, want) in table {
        let link = LinkIdle {
            idle_here,
            peer_aware,
            peer_idle,
            peer_sleeper,
        };
        assert_eq!(link_mode(link), want, "{link:?}");
    }
}

#[test]
fn dead_after_table() {
    let normal = secs(30);
    let table = [
        (LinkMode::Normal, normal),
        (LinkMode::IdleHere { peer_aware: false }, normal),
        (LinkMode::IdleHere { peer_aware: true }, IDLE_DEAD_AFTER),
        (LinkMode::IdleThere, IDLE_DEAD_AFTER),
        (LinkMode::SleeperThere, IDLE_DEAD_AFTER),
    ];
    for (mode, want) in table {
        assert_eq!(mode.dead_after(normal), want, "{mode:?}");
    }
}

#[test]
fn both_awake() {
    let table = [
        (LinkMode::Normal, true),
        (LinkMode::IdleHere { peer_aware: false }, false),
        (LinkMode::IdleHere { peer_aware: true }, false),
        (LinkMode::IdleThere, false),
        (LinkMode::SleeperThere, true),
    ];
    for (mode, want) in table {
        assert_eq!(mode.both_awake(), want, "{mode:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn sleeper_link_pings_on_its_timer() {
    let (_mode, beat, watch) = link(LinkMode::SleeperThere);
    let mut keep = Keepalive::new(watch, secs(5));
    next_beat(&beat);
    assert!(!due_within(&mut keep, secs(4)).await);
    assert!(due_within(&mut keep, secs(2)).await);
}

#[tokio::test(start_paused = true)]
async fn keepalive_to_idle_peer_is_silent() {
    let (mode, beat, watch) = link(LinkMode::IdleThere);
    let mut keep = Keepalive::new(watch, secs(5));
    assert!(!due_within(&mut keep, secs(60)).await);
    next_beat(&beat);
    assert!(!due_within(&mut keep, Duration::ZERO).await);

    mode.send_replace(LinkMode::Normal);
    assert!(!due_within(&mut keep, secs(4)).await);
    assert!(due_within(&mut keep, secs(2)).await);
}

#[tokio::test(start_paused = true)]
async fn mode_change_with_the_same_source_keeps_the_timer() {
    let (mode, _beat, watch) = link(LinkMode::Normal);
    let mut keep = Keepalive::new(watch, secs(10));
    assert!(!due_within(&mut keep, secs(9)).await);
    // The timer sees only the last value: the source is the same as before.
    mode.send_replace(LinkMode::IdleThere);
    mode.send_replace(LinkMode::Normal);
    assert!(due_within(&mut keep, secs(2)).await);
}
