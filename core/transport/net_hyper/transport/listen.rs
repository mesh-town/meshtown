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
/// Overall limit for the whole announcement, retries included. A `listen` future that is dropped midway leaves the
/// fork server in its starting phase (the next `listen` would fail with `ALREADY_LISTENING`), so a hung attempt is
/// not retried on the same server: the error goes up and the slot start rebinds with a new transport.
/// Not shorter than the `LISTEN_TRIES` band (30 attempts, 1 s apart), so a long `SUSPENDED` ends as it always did,
/// and half of the 60 s rebind window of a slot, so a second attempt still fits after a hung one.
const LISTEN_DEADLINE: Duration = Duration::from_secs(30);
/// The journal line about a postponed announcement is written at most this often.
const SAY_EVERY: Duration = Duration::from_secs(5);

/// Server announcement; the outcome is in `ListenOutcome`.
pub(super) async fn run_listen(
    state: watch::Sender<ListenOutcome>,
    server: PeeroxideServer,
    kp: KeyPair,
    closed: watch::Receiver<bool>,
) {
    announce(state, || server.listen(kp.clone()), closed).await;
}

/// The body of `run_listen` over any `listen`: retries under the overall limit and publishes the outcome.
pub(super) async fn announce<F, Fut>(
    state: watch::Sender<ListenOutcome>,
    listen: F,
    closed: watch::Receiver<bool>,
) where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<(), DhtError>>,
{
    let res = listen_with_deadline(LISTEN_DEADLINE, listen, || *closed.borrow()).await;
    state.send_replace(Some(res));
}

/// `listen_retrying` under an overall limit; the outcome is the error text the start reports.
pub(super) async fn listen_with_deadline<F, Fut>(
    deadline: Duration,
    listen: F,
    closing: impl Fn() -> bool,
) -> Result<(), String>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<(), DhtError>>,
{
    match tokio::time::timeout(deadline, listen_retrying(listen, closing)).await {
        Ok(res) => res.map_err(|e| e.to_string()),
        Err(_) => Err(format!(
            "announce did not finish in {} s",
            deadline.as_secs()
        )),
    }
}

/// Whether the node was destroyed (the fork reports this instead of `SUSPENDED` when the reply to a dropped
/// `suspend` is read after `resume`).
fn is_destroyed(e: &DhtError) -> bool {
    matches!(e, DhtError::Destroyed)
}

/// Whether the node refused because it is suspended (the code, not a variant, tells it).
fn is_suspended(e: &DhtError) -> bool {
    match (e, suspended()) {
        (DhtError::Backend(a), DhtError::Backend(b)) => *a == b,
        _ => false,
    }
}

/// Calls `listen` until it succeeds, fails with something other than `SUSPENDED` (or `Destroyed` while the
/// transport is open: `closing()` is false), or `LISTEN_TRIES` is used up.
pub(super) async fn listen_retrying<F, Fut>(
    mut listen: F,
    closing: impl Fn() -> bool,
) -> Result<(), DhtError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<(), DhtError>>,
{
    let mut last_said: Option<Instant> = None;
    let mut tries = 1;
    loop {
        let err = match listen().await {
            Err(e) if is_suspended(&e) || (is_destroyed(&e) && !closing()) => e,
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
