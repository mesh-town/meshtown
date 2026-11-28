//! The server announcement. A node whose network is changing is suspended and refuses to announce itself;
//! the announcement is retried for a while instead of failing the start.

use super::ListenOutcome;
use crate::node::output::say;
use std::future::Future;
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::{sleep, Instant};
use townjump_dht::{DhtError, DhtServer, KeyPair};
use townjump_dht_peeroxide::error::suspended;
use townjump_dht_peeroxide::PeeroxideServer;

/// Pause between two announcement attempts of a suspended node.
const LISTEN_PAUSE: Duration = Duration::from_secs(1);
/// How many attempts are made in all before the `SUSPENDED` error goes up.
const LISTEN_TRIES: u32 = 30;
/// The journal line about a postponed announcement is written at most this often.
const SAY_EVERY: Duration = Duration::from_secs(5);

/// Server announcement; the outcome is in `ListenOutcome`.
pub(super) async fn run_listen(
    state: watch::Sender<ListenOutcome>,
    server: PeeroxideServer,
    kp: KeyPair,
) {
    let res = listen_retrying(|| server.listen(kp.clone())).await;
    state.send_replace(Some(res.map_err(|e| e.to_string())));
}

/// Whether the node refused because it is suspended (the code, not a variant, tells it).
fn is_suspended(e: &DhtError) -> bool {
    match (e, suspended()) {
        (DhtError::Backend(a), DhtError::Backend(b)) => *a == b,
        _ => false,
    }
}

/// Calls `listen` until it succeeds, fails with something other than `SUSPENDED`, or `LISTEN_TRIES` is used up.
pub(super) async fn listen_retrying<F, Fut>(mut listen: F) -> Result<(), DhtError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<(), DhtError>>,
{
    let mut last_said: Option<Instant> = None;
    let mut tries = 1;
    loop {
        let err = match listen().await {
            Err(e) if is_suspended(&e) => e,
            other => return other,
        };
        if tries >= LISTEN_TRIES {
            return Err(err);
        }
        say_postponed(&mut last_said);
        sleep(LISTEN_PAUSE).await;
        tries += 1;
    }
}

fn say_postponed(last_said: &mut Option<Instant>) {
    let due = last_said.is_none_or(|t| t.elapsed() >= SAY_EVERY);
    if due {
        say("hyper", "announce postponed: the network is changing");
        *last_said = Some(Instant::now());
    }
}

#[cfg(test)]
#[path = "listen_tests.rs"]
mod tests;
