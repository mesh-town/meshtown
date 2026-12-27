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
    let mut keep = Keepalive::new(watch, secs(5), WhenPeerIdle::Silent);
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
    let mut keep = Keepalive::new(watch, secs(5), WhenPeerIdle::Silent);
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
            let mut keep = Keepalive::new(watch, secs(5), WhenPeerIdle::Silent);
            drop((mode, beat));
            due_within(&mut keep, secs(60)).await
        });
        let _ = done.send(due);
    });
    assert_eq!(ended.recv_timeout(secs(10)), Ok(false));
}

#[test]
fn link_mode_table() {
    use LinkMode::{IdleHere, IdleThere, Normal};
    let aware = IdleHere { peer_aware: true };
    let unaware = IdleHere { peer_aware: false };
    let table = [
        (false, false, false, Normal),
        (false, false, true, IdleThere),
        (false, true, false, Normal),
        (false, true, true, IdleThere),
        (true, false, false, unaware),
        (true, false, true, unaware),
        (true, true, false, aware),
        (true, true, true, aware),
    ];
    for (idle_here, peer_aware, peer_idle, want) in table {
        let link = LinkIdle {
            idle_here,
            peer_aware,
            peer_idle,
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
    ];
    for (mode, want) in table {
        assert_eq!(mode.dead_after(normal), want, "{mode:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn keepalive_to_idle_peer_is_silent_or_timed() {
    let (mode, beat, watch) = link(LinkMode::IdleThere);
    let mut session = Keepalive::new(watch.clone(), secs(5), WhenPeerIdle::Silent);
    assert!(!due_within(&mut session, secs(60)).await);
    next_beat(&beat);
    assert!(!due_within(&mut session, Duration::ZERO).await);

    let mut flood = Keepalive::new(watch, secs(10), WhenPeerIdle::Timer);
    assert!(!due_within(&mut flood, secs(9)).await);
    assert!(due_within(&mut flood, secs(2)).await);
    next_beat(&beat);
    assert!(!due_within(&mut flood, secs(9)).await);

    mode.send_replace(LinkMode::Normal);
    assert!(!due_within(&mut session, secs(4)).await);
    assert!(due_within(&mut session, secs(2)).await);
}

#[tokio::test(start_paused = true)]
async fn mode_change_with_the_same_source_keeps_the_timer() {
    let (mode, _beat, watch) = link(LinkMode::Normal);
    let mut keep = Keepalive::new(watch, secs(10), WhenPeerIdle::Timer);
    assert!(!due_within(&mut keep, secs(9)).await);
    mode.send_replace(LinkMode::IdleThere);
    assert!(due_within(&mut keep, secs(2)).await);
}
