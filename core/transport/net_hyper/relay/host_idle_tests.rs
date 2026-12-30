//! The relay node follows the idle mode of this node: a new relay gets the mode at once, a running one gets each change
//! and each beat, also while the host is busy with a tick. Time is virtual.

use super::*;
use crate::transport::net::idle::BEAT;
use crate::transport::net_hyper::beat::Maintenance;
use crate::transport::net_hyper::relay::served::{offer_of, Offer, RelayLoad, ServedRelay};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tokio::time::sleep;
use townjump_dht_peeroxide::NatKind;

const HALF_SECOND: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    OnBeat(bool),
    Beat,
}

use Call::{Beat, OnBeat};

/// Writes down what the host tells it; each reading of its reachability takes `offer_time`.
#[derive(Clone, Default)]
struct Recorder {
    calls: Arc<Mutex<Vec<Call>>>,
    offer_time: Duration,
}

impl Maintenance for Recorder {
    fn set_on_beat(&self, on: bool) {
        self.calls.lock().unwrap().push(OnBeat(on));
    }

    fn beat(&self) {
        self.calls.lock().unwrap().push(Beat);
    }
}

impl ServedRelay for Recorder {
    fn key(&self) -> [u8; 32] {
        [5; 32]
    }

    async fn offer(&self) -> Offer {
        sleep(self.offer_time).await;
        offer_of(self.key(), NatKind::Consistent, None)
    }

    fn load(&self) -> RelayLoad {
        RelayLoad::default()
    }

    async fn close(self) {}
}

fn node() -> NodeMode {
    NodeMode {
        adaptive: true,
        persistent: false,
        firewalled: true,
        address: None,
    }
}

struct Rig {
    idle: IdleSwitch,
    relay: Recorder,
    /// Whether the relay can start.
    network: Arc<AtomicBool>,
    host: RelayHost,
}

/// A host in a node with the idle mode `on`.
async fn rig(on: bool, network: bool, offer_time: Duration) -> Rig {
    let idle = IdleSwitch::new();
    idle.set(on);
    let relay = Recorder {
        offer_time,
        ..Recorder::default()
    };
    let network = Arc::new(AtomicBool::new(network));
    let start = start_with(&relay, &network);
    let host = spawn_host_on(&idle, Arc::new(node), start, RELAY_MODE_POLL);
    let rig = Rig {
        idle,
        relay,
        network,
        host,
    };
    rig.after(Duration::ZERO).await;
    rig
}

fn start_with(relay: &Recorder, network: &Arc<AtomicBool>) -> StartRelay<Recorder> {
    let (relay, network) = (relay.clone(), network.clone());
    Arc::new(move || {
        let started = match network.load(Ordering::SeqCst) {
            true => Ok(relay.clone()),
            false => Err(DhtError::Backend("no network".into())),
        };
        Box::pin(async move { started })
    })
}

impl Rig {
    /// All the calls so far, after `time` and half a second more, so a beat at the end counts.
    async fn after(&self, time: Duration) -> Vec<Call> {
        sleep(time + HALF_SECOND).await;
        self.relay.calls.lock().unwrap().clone()
    }
}

#[tokio::test(start_paused = true)]
async fn a_running_relay_beats_only_while_the_node_is_idle() {
    let r = rig(false, true, Duration::ZERO).await;
    assert_eq!(r.after(BEAT * 3).await, [OnBeat(false)]);
    r.idle.set(true);
    let idle = [OnBeat(false), OnBeat(true), Beat, Beat, Beat];
    assert_eq!(r.after(BEAT * 2).await, idle);
    r.idle.set(false);
    let calls = r.after(BEAT * 3).await;
    assert_eq!(calls[..5], idle);
    assert_eq!(calls[5..], [OnBeat(false)]);
    r.host.close().await;
}

/// The first start fails, so the relay starts at the second tick, 30 s later: the beats before it are not for it.
#[tokio::test(start_paused = true)]
async fn a_relay_that_starts_in_the_idle_mode_is_on_the_beat_at_once() {
    let r = rig(true, false, Duration::ZERO).await;
    r.network.store(true, Ordering::SeqCst);
    assert_eq!(r.after(RELAY_MODE_POLL - HALF_SECOND).await, [OnBeat(true)]);
    assert_eq!(r.after(BEAT / 2).await, [OnBeat(true), Beat]);
    r.host.close().await;
}

/// A reading takes 25 s here, longer than the time between two beats.
#[tokio::test(start_paused = true)]
async fn a_beat_during_a_tick_of_the_host_is_not_lost() {
    let r = rig(false, true, Duration::from_secs(25)).await;
    r.idle.set(true);
    let calls = r.after(Duration::from_secs(60)).await;
    // The beats at 0 and 20 s come during the first reading and count as one; the third one comes during the wait.
    assert_eq!(calls, [OnBeat(false), OnBeat(true), Beat, Beat]);
    r.host.close().await;
}

/// The switch goes back at the end, for a run of all tests in one process.
#[tokio::test(start_paused = true)]
async fn the_host_of_a_transport_follows_the_switch_of_the_process() {
    let relay = Recorder::default();
    let start = start_with(&relay, &Arc::new(AtomicBool::new(true)));
    let host = spawn_host(Arc::new(node), start, RELAY_MODE_POLL);
    sleep(HALF_SECOND).await;
    idle::process().set(true);
    sleep(HALF_SECOND).await;
    idle::process().set(false);
    sleep(HALF_SECOND).await;
    let calls = relay.calls.lock().unwrap().clone();
    assert_eq!(calls, [OnBeat(false), OnBeat(true), Beat, OnBeat(false)]);
    host.close().await;
}
