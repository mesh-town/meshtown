//! Which calls the library gets when the node goes idle, beats and wakes; time is paused.

use super::*;
use crate::node::output;
use crate::transport::net_hyper::test_cluster::cluster;
use std::sync::Mutex;
use std::time::Duration;
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};
use townjump_dht_peeroxide::PeeroxideFactory;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    OnBeat(bool),
    Beat,
}

use Call::{Beat, OnBeat};

#[derive(Default)]
struct Recorder(Mutex<Vec<Call>>);

impl Maintenance for Recorder {
    fn set_on_beat(&self, on: bool) {
        self.0.lock().unwrap().push(OnBeat(on));
    }

    fn beat(&self) {
        self.0.lock().unwrap().push(Beat);
    }
}

struct Rig {
    idle: &'static IdleSwitch,
    library: Arc<Recorder>,
    closed: watch::Sender<bool>,
    task: JoinHandle<()>,
}

/// The task of a node that starts with the idle mode `on`.
async fn rig(on: bool) -> Rig {
    let idle: &'static IdleSwitch = Box::leak(Box::default());
    idle.set(on);
    let library = Arc::new(Recorder::default());
    let (closed, closed_rx) = watch::channel(false);
    let task = output::spawn(follow_idle(idle, library.clone(), closed_rx));
    let rig = Rig {
        idle,
        library,
        closed,
        task,
    };
    rig.after(0).await;
    rig
}

impl Rig {
    /// The calls of the next `seconds`; half a second more, so a beat at the end counts.
    async fn after(&self, seconds: u64) -> Vec<Call> {
        sleep(Duration::from_secs(seconds) + Duration::from_millis(500)).await;
        self.library.0.lock().unwrap().clone()
    }
}

#[tokio::test(start_paused = true)]
async fn the_library_beats_with_the_node_and_only_while_it_is_idle() {
    let r = rig(false).await;
    assert_eq!(r.after(60).await, [OnBeat(false)]);
    r.idle.set(true);
    let idle = [OnBeat(false), OnBeat(true), Beat, Beat, Beat];
    assert_eq!(r.after(40).await, idle);
    r.idle.set(false);
    let calls = r.after(60).await;
    assert_eq!(calls[..5], idle);
    assert_eq!(calls[5..], [OnBeat(false)]);
}

#[tokio::test(start_paused = true)]
async fn a_transport_that_starts_in_the_idle_mode_is_on_the_beat() {
    let r = rig(true).await;
    assert_eq!(r.after(20).await, [OnBeat(true), Beat]);
}

#[tokio::test(start_paused = true)]
async fn the_task_ends_when_the_transport_closes() {
    let r = rig(true).await;
    r.closed.send_replace(true);
    timeout(Duration::from_secs(1), r.task)
        .await
        .expect("the task still runs")
        .expect("the task failed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_mode_and_the_beat_reach_the_node_of_a_relay() {
    let cl = cluster(1).await;
    let factory = PeeroxideFactory {
        bootstrap: Some(cl.bootstrap()),
        ..Default::default()
    };
    let relay = factory.create_relay(None).await.expect("a relay");
    let node: &dyn Maintenance = &relay;
    node.set_on_beat(true);
    node.beat();
    assert_eq!(relay.beats(), Some(1));
    node.set_on_beat(false);
    assert_eq!(relay.beats(), None);
    relay.close().await;
}
