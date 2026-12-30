//! Exit traffic speed per peer: how many bytes per second go through the exit.
//!
//! What it does: `ExitTraffic` is the node's registry; for each EXIT connection `watch` spawns a task,
//! once per `TICK` it puts the connection's `sent_bytes + recv_bytes` delta into the registry; `rates_at`
//! returns the sum of samples over `WINDOW` divided by its length — bytes/s per peer and direction.
//! Besides the window, every sample is added to a bucket of its UTC day (`totals`): the bytes through the
//! exit over the last 7 days (today and 6 before), per peer and direction; the speed window does not touch them.
//! The buckets live in `exit-traffic.json` beside the settings (`traffic_store`): loaded in `with_path`,
//! written by `flush` (the node calls it every minute and on shutdown), so the totals survive a restart.
//! Direction is the connection's side: `ThroughPeer` — our outgoing EXIT connections (we go
//! through the peer), `ThroughUs` — incoming ones (the peer goes through us).
//! `PORT` connections (port forwarding) are watched the same way and add up with the exit ones.
//! What it doesn't do: it doesn't count volume probes, sync, or direct exit; doesn't print
//! lines; doesn't know the roles of the badge ring.
//! Links: `ExitService::handle` calls `watch(.., ThroughUs)`, `pool_dial::Dial::connect` —
//! `watch(.., ThroughPeer)`; `PortServer` calls `watch(.., ThroughUs)`, and the `Opener` pools and the proxy
//! port pools call `watch(.., ThroughPeer)` for `PORT`; read by `node_ctl::snapshot::collect` through `rates_at`.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::traffic_store::{self, day_of, Days};
use crate::node::output::say;
use crate::transport::net::{PeerConn, PeerId};
use crate::transport::net_mainline::unix_now;
use tokio::time::sleep;

/// The window over which speed is computed.
pub const WINDOW: Duration = Duration::from_secs(10);

/// Sampling step of the `watch` task.
pub const TICK: Duration = Duration::from_secs(1);

/// How often the node writes the totals file.
pub const FLUSH_EVERY: Duration = Duration::from_secs(60);

/// Whose traffic: ours through a peer as an exit, or a peer's through our exit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    ThroughPeer,
    ThroughUs,
}

/// Speed per peer, bytes/s (sent + received).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PeerRate {
    pub through_peer_bps: u64,
    pub through_us_bps: u64,
}

/// Bytes through the exit over the last 7 days, per peer (sent + received).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PeerTotals {
    pub through_peer_bytes: u64,
    pub through_us_bytes: u64,
}

type Samples = HashMap<(PeerId, Direction), VecDeque<(Instant, u64)>>;

#[derive(Default)]
struct ExitTrafficState {
    samples: Samples,
    days: Days,
    path: Option<PathBuf>,
    dirty: bool,
}

/// The one place that picks the field of a peer's row by direction.
pub(super) fn slot<'a>(
    dir: Direction,
    through_peer: &'a mut u64,
    through_us: &'a mut u64,
) -> &'a mut u64 {
    match dir {
        Direction::ThroughPeer => through_peer,
        Direction::ThroughUs => through_us,
    }
}

/// Registry of exit traffic samples; clones share one state.
#[derive(Clone, Default)]
pub struct ExitTraffic(Arc<Mutex<ExitTrafficState>>);

fn total_bytes(conn: &dyn PeerConn) -> u64 {
    let link = conn.link();
    link.sent_bytes.saturating_add(link.recv_bytes)
}

impl ExitTraffic {
    /// A registry that keeps its 7-day totals in the file `path`; `None` — in memory only. Reads the file now.
    pub fn with_path(path: Option<PathBuf>) -> ExitTraffic {
        let days = path
            .as_deref()
            .map(|p| traffic_store::load(p, day_of(unix_now())))
            .unwrap_or_default();
        let state = ExitTrafficState {
            days,
            path,
            ..ExitTrafficState::default()
        };
        ExitTraffic(Arc::new(Mutex::new(state)))
    }

    /// Writes the file if new bytes came since the last write; an error is a log line.
    pub fn flush(&self) {
        let mut state = self.0.lock().unwrap();
        let Some(path) = state.path.clone().filter(|_| state.dirty) else {
            return;
        };
        traffic_store::trim(&mut state.days, day_of(unix_now()));
        state.dirty = false;
        if let Err(e) = traffic_store::save(&path, &state.days) {
            state.dirty = true;
            say("cache", format!("exit traffic not written: {e}"));
        }
    }

    /// A task that calls `flush` once per `FLUSH_EVERY`.
    pub fn spawn_flush(&self) -> tokio::task::AbortHandle {
        let traffic = self.clone();
        crate::node::output::spawn(async move {
            loop {
                sleep(FLUSH_EVERY).await;
                traffic.flush();
            }
        })
        .abort_handle()
    }

    /// Watches a connection: once per `TICK` puts in the byte delta, on close the last one, and exits.
    pub fn watch(&self, conn: Arc<dyn PeerConn>, dir: Direction) {
        let (traffic, peer, mut prev) = (self.clone(), conn.peer(), total_bytes(&*conn));
        crate::node::output::spawn(async move {
            while traffic.tick(&*conn, peer, dir, &mut prev).await {}
        });
    }

    /// One task step: waits for `TICK`, writes a delta; `false` — the connection is closed, the task is done.
    async fn tick(
        &self,
        conn: &dyn PeerConn,
        peer: PeerId,
        dir: Direction,
        prev: &mut u64,
    ) -> bool {
        sleep(TICK).await;
        let closed = conn.is_closed();
        let now = total_bytes(conn);
        self.add(peer, dir, now.saturating_sub(*prev), Instant::now());
        *prev = now;
        !closed
    }

    /// Writes a sample and drops this key's samples older than the window: memory doesn't grow without reads.
    pub(super) fn add(&self, peer: PeerId, dir: Direction, bytes: u64, at: Instant) {
        self.add_on(peer, dir, bytes, at, day_of(unix_now()));
    }

    /// `add` into the bucket of a given UTC day.
    pub(super) fn add_on(&self, peer: PeerId, dir: Direction, bytes: u64, at: Instant, day: u64) {
        if bytes == 0 {
            return;
        }
        let mut state = self.0.lock().unwrap();
        let total = state
            .days
            .entry(day)
            .or_default()
            .entry((peer, dir))
            .or_default();
        *total = total.saturating_add(bytes);
        state.dirty = true;
        let queue = state.samples.entry((peer, dir)).or_default();
        queue.push_back((at, bytes));
        let from = at.checked_sub(WINDOW);
        queue.retain(|&(t, _)| from.is_none_or(|from| t > from));
    }

    /// Speeds per peer at moment `now`; peers with no samples in the window are left out of the answer.
    pub fn rates_at(&self, now: Instant) -> HashMap<PeerId, PeerRate> {
        let from = now.checked_sub(WINDOW);
        let mut state = self.0.lock().unwrap();
        let map = &mut state.samples;
        map.retain(|_, queue| {
            queue.retain(|&(t, _)| from.is_none_or(|from| t > from));
            !queue.is_empty()
        });
        let mut rates: HashMap<PeerId, PeerRate> = HashMap::new();
        for (&(peer, dir), queue) in map.iter() {
            let bps = queue.iter().map(|&(_, b)| b).sum::<u64>() / WINDOW.as_secs();
            let rate = rates.entry(peer).or_default();
            *slot(dir, &mut rate.through_peer_bps, &mut rate.through_us_bps) = bps;
        }
        rates
    }

    /// Bytes through the exit over the 7 days ending at UTC day `today`, per peer; older buckets are dropped.
    pub fn totals(&self, today: u64) -> HashMap<PeerId, PeerTotals> {
        let mut state = self.0.lock().unwrap();
        traffic_store::trim(&mut state.days, today);
        let mut out: HashMap<PeerId, PeerTotals> = HashMap::new();
        for (&(peer, dir), &bytes) in state.days.values().flatten() {
            let t = out.entry(peer).or_default();
            let field = slot(dir, &mut t.through_peer_bytes, &mut t.through_us_bytes);
            *field = field.saturating_add(bytes);
        }
        out
    }
}

#[cfg(test)]
#[path = "traffic_tests.rs"]
mod tests;
