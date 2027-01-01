//! Asks the node of the library for its outside address and keeps the last known one. The node learns the address
//! from answers of other nodes, and a network change gives a new one, so the question repeats.

use std::future::Future;
use std::net::Ipv4Addr;
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::sleep;

use crate::transport::net::beat_wait::BeatWait;
use crate::transport::net::outside_addr::OutsideAddr;

/// The wait before the next question while no address is known.
const ASK_UNKNOWN: Duration = Duration::from_secs(5);
/// The wait before the next question after the first address.
const ASK_KNOWN: Duration = Duration::from_secs(60);

/// Writes what `read` gives into `store` until the transport closes. An error of `read` counts as "not known".
pub(super) async fn follow_outside<E, F>(
    read: impl FnMut() -> F,
    store: &OutsideAddr,
    wait: BeatWait,
    mut closed: watch::Receiver<bool>,
) where
    F: Future<Output = Result<Option<Ipv4Addr>, E>>,
{
    tokio::select! {
        biased;
        _ = closed.wait_for(|c| *c) => {}
        () = follow(read, store, wait) => {}
    }
}

/// Never ends. While this node is idle, the next question waits for the common beat.
async fn follow<E, F>(mut read: impl FnMut() -> F, store: &OutsideAddr, mut wait: BeatWait)
where
    F: Future<Output = Result<Option<Ipv4Addr>, E>>,
{
    loop {
        store.note(read().await.ok().flatten());
        wait.due(sleep(pause(store))).await;
    }
}

fn pause(store: &OutsideAddr) -> Duration {
    match store.current() {
        None => ASK_UNKNOWN,
        Some(_) => ASK_KNOWN,
    }
}

#[cfg(test)]
#[path = "outside_watch_tests.rs"]
mod tests;
