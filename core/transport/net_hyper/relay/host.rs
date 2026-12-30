//! The relay node of this member: started while its owner may serve one, announced to the network once the relay
//! has measured its reachability (with its address when open, by key alone behind a consistent NAT), closed when
//! it turns out unfit or shows nothing in time, and stopped with the transport.

use crate::transport::net::idle::{self, IdleSwitch};
use crate::transport::net::stream::BoxFuture;
use crate::transport::net::task_label;
use crate::transport::net_hyper::beat::IdleFollower;
use crate::transport::net_hyper::relay::served::{Offer, ServedRelay};
use crate::transport::net_hyper::relay::step::{relay_wanted, HostState, HostStep};
use crate::transport::net_hyper::relay::RelayAdvert;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use townjump_dht::{DhtError, NodeMode};
use townjump_dht_peeroxide::PeeroxideRelay;

/// How often the node mode is polled.
pub(crate) const RELAY_MODE_POLL: Duration = Duration::from_secs(30);
/// How long `close` waits for the host task; a relay that needs more time leaves its record to expire.
const HOST_CLOSE_WAIT: Duration = Duration::from_secs(1);

/// Starts the relay node.
pub(crate) type StartRelay<R = PeeroxideRelay> =
    Arc<dyn Fn() -> BoxFuture<'static, Result<R, DhtError>> + Send + Sync>;

/// The running host: the announced relay and the stop switch.
pub(crate) struct RelayHost {
    keys: watch::Receiver<Option<RelayAdvert>>,
    serving: watch::Receiver<bool>,
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

impl RelayHost {
    /// The announced relay (key and, when it has one, address): `Some` while announced, `None` otherwise.
    pub(crate) fn keys(&self) -> watch::Receiver<Option<RelayAdvert>> {
        self.keys.clone()
    }

    /// Whether this relay carries a pair of other members right now (refreshed once per tick, so a sighting
    /// holds for a whole `RELAY_MODE_POLL`); `false` while there is no relay.
    pub(crate) fn serving(&self) -> watch::Receiver<bool> {
        self.serving.clone()
    }

    /// Stops the host and its relay; gives up on the task after `HOST_CLOSE_WAIT`.
    pub(crate) async fn close(self) {
        let _ = self.stop.send(true);
        let mut task = self.task;
        if tokio::time::timeout(HOST_CLOSE_WAIT, &mut task)
            .await
            .is_err()
        {
            task.abort();
        }
    }
}

/// Starts the host task: a step right away and then once per `poll`. The relay follows the idle mode of the process.
pub(crate) fn spawn_host<R: ServedRelay>(
    mode: Arc<dyn Fn() -> NodeMode + Send + Sync>,
    start: StartRelay<R>,
    poll: Duration,
) -> RelayHost {
    spawn_host_on(idle::process(), mode, start, poll)
}

fn spawn_host_on<R: ServedRelay>(
    idle: &IdleSwitch,
    mode: Arc<dyn Fn() -> NodeMode + Send + Sync>,
    start: StartRelay<R>,
    poll: Duration,
) -> RelayHost {
    let (keys_tx, keys) = watch::channel(None);
    let (serving_tx, serving) = watch::channel(false);
    let (stop, stop_rx) = watch::channel(false);
    let host = Host {
        mode,
        start,
        keys: keys_tx,
        serving: serving_tx,
        stop: stop_rx,
        idle: IdleFollower::new(idle),
    };
    let task = task_label::spawn(host.run(poll));
    RelayHost {
        keys,
        serving,
        stop,
        task,
    }
}

struct Host<R: ServedRelay> {
    mode: Arc<dyn Fn() -> NodeMode + Send + Sync>,
    start: StartRelay<R>,
    keys: watch::Sender<Option<RelayAdvert>>,
    serving: watch::Sender<bool>,
    stop: watch::Receiver<bool>,
    idle: IdleFollower,
}

impl<R: ServedRelay> Host<R> {
    async fn run(mut self, poll: Duration) {
        let mut state = HostState::default();
        let mut relay = None;
        loop {
            self.tick(&mut state, &mut relay).await;
            if self.pause(poll, &relay).await {
                break;
            }
        }
        // Only a change is signalled: a key channel that holds `None` already ends with the sender.
        self.keys.send_if_modified(|key| key.take().is_some());
        self.serving.send_replace(false);
        close_relay(relay).await;
    }

    /// Waits one poll interval while the relay follows the idle mode; `true` when the host was stopped (or dropped)
    /// meanwhile.
    async fn pause(&mut self, poll: Duration, relay: &Option<R>) -> bool {
        tokio::select! {
            biased;
            _ = self.stop.wait_for(|s| *s) => true,
            () = tokio::time::sleep(poll) => false,
            () = self.idle.follow(relay.as_ref()) => false,
        }
    }

    async fn tick(&mut self, state: &mut HostState, relay: &mut Option<R>) {
        let wanted = relay_wanted(&(self.mode)());
        let mut step = state.step(wanted, offer(relay).await, Instant::now());
        if step == HostStep::Start {
            self.start_relay(state, relay).await;
            step = state.step(wanted, offer(relay).await, Instant::now());
        }
        self.apply(state, relay, step).await;
        let serving = state.serving(relay.as_ref().map(R::load));
        self.serving.send_if_modified(|now| {
            *now != serving && {
                *now = serving;
                true
            }
        });
    }

    /// Starts the relay unless stopped meanwhile; a failed start is retried at the next tick.
    async fn start_relay(&mut self, state: &mut HostState, relay: &mut Option<R>) {
        let outcome = tokio::select! {
            _ = self.stop.wait_for(|s| *s) => return,
            outcome = (self.start)() => outcome,
        };
        let started = outcome.map_err(|e| tracing::warn!("relay: start failed: {e}"));
        let Ok(node) = started else {
            return;
        };
        tracing::debug!("relay: started as {}", short(&node.key()));
        self.idle.start(&node);
        state.started(Instant::now());
        *relay = Some(node);
    }

    async fn apply(&self, state: &mut HostState, relay: &mut Option<R>, step: HostStep) {
        match step {
            HostStep::Advertise(advert) => self.announce(state, Some(advert)),
            HostStep::Retract => self.announce(state, None),
            HostStep::Restart => self.restart(state, relay).await,
            HostStep::Start | HostStep::Stay => {}
        }
    }

    fn announce(&self, state: &mut HostState, advert: Option<RelayAdvert>) {
        state.advertised(advert, Instant::now());
        self.keys.send_replace(advert);
    }

    /// Closes the relay that is unfit or shows nothing; the next one starts after `RELAY_RETRY`.
    async fn restart(&self, state: &mut HostState, relay: &mut Option<R>) {
        tracing::debug!(
            "relay: not reachable from outside through this network, closing the relay"
        );
        self.keys.send_replace(None);
        close_relay(relay.take()).await;
        state.stopped(Instant::now());
    }
}

/// What the running relay can be announced as; `Wait` while there is no relay.
async fn offer<R: ServedRelay>(relay: &Option<R>) -> Offer {
    match relay {
        Some(node) => node.offer().await,
        None => Offer::Wait,
    }
}

async fn close_relay<R: ServedRelay>(relay: Option<R>) {
    if let Some(node) = relay {
        node.close().await;
    }
}

fn short(key: &[u8; 32]) -> String {
    key.iter().take(4).map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
#[path = "host_close_tests.rs"]
mod close_tests;

#[cfg(test)]
#[path = "host_idle_tests.rs"]
mod idle_tests;

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "host_reach_tests.rs"]
mod reach_tests;

#[cfg(test)]
#[path = "host_serving_tests.rs"]
mod serving_tests;

#[cfg(test)]
#[path = "host_nat_tests.rs"]
mod nat_tests;
