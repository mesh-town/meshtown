//! The server announcement. A node whose network is changing is suspended and refuses to announce itself;
//! the announcement is retried for a while instead of failing at once. After a failure it goes on in the
//! background until it succeeds or the transport closes.

use super::ListenOutcome;
use crate::node::output::say;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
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
/// Overall limit for the whole announcement, retries included: a safety net against a `listen` that hangs without
/// an answer. The fork returns the server to idle when a `listen` future is dropped, so the next attempt on the
/// same server is safe.
/// Not shorter than the `LISTEN_TRIES` band (30 attempts, 1 s apart), so a long `SUSPENDED` ends as it always did,
/// and half of the 60 s rebind window of a slot, so a second attempt still fits after a hung one.
const LISTEN_DEADLINE: Duration = Duration::from_secs(30);
/// The journal line about a postponed announcement is written at most this often.
const SAY_EVERY: Duration = Duration::from_secs(5);
/// Pause between a failed announcement and the next one in the background.
const RETRY_PAUSE: Duration = Duration::from_secs(15);
/// An announcement that took longer than this gets a journal line.
const SLOW_ANNOUNCE: Duration = Duration::from_secs(3);

/// Server announcement; every outcome goes to `ListenOutcome`.
pub(super) async fn run_listen(
    state: watch::Sender<ListenOutcome>,
    server: PeeroxideServer,
    kp: KeyPair,
    closed: watch::Receiver<bool>,
) {
    announce(state, closed, || server.listen(kp.clone())).await;
}

/// The body of `run_listen` over any `listen`: publishes each outcome. After a failure it waits and tries again,
/// until success, `Destroyed` or the close of the transport. A close does not drop a started `listen`.
pub(super) async fn announce<F, Fut>(
    state: watch::Sender<ListenOutcome>,
    mut closed: watch::Receiver<bool>,
    mut listen: F,
) where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<(), DhtError>>,
{
    let began = Instant::now();
    loop {
        let (res, destroyed) = attempt(&mut listen).await;
        let announced = res.is_ok();
        state.send_replace(Some(res));
        if announced {
            return say_if_slow(began.elapsed());
        }
        if destroyed || !pause_unless_closed(&mut closed).await {
            return;
        }
    }
}

/// One attempt under the overall limit; the flag tells that the node is gone.
async fn attempt<F, Fut>(listen: &mut F) -> (Result<(), String>, bool)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<(), DhtError>>,
{
    let destroyed = AtomicBool::new(false);
    let res = listen_with_deadline(LISTEN_DEADLINE, || {
        let next = listen();
        let destroyed = &destroyed;
        async move {
            let res = next.await;
            let gone = matches!(res, Err(DhtError::Destroyed));
            destroyed.fetch_or(gone, Ordering::Relaxed);
            res
        }
    })
    .await;
    (res, destroyed.into_inner())
}

/// Waits `RETRY_PAUSE`. `false`: the transport closed or was dropped.
async fn pause_unless_closed(closed: &mut watch::Receiver<bool>) -> bool {
    tokio::select! {
        biased;
        _ = closed.wait_for(|c| *c) => false,
        () = sleep(RETRY_PAUSE) => true,
    }
}

fn say_if_slow(took: Duration) {
    if let Some(line) = slow_line(took) {
        say("hyper", line);
    }
}

/// The journal line for an announcement that took longer than `SLOW_ANNOUNCE`.
fn slow_line(took: Duration) -> Option<String> {
    let secs = took.as_secs();
    (took > SLOW_ANNOUNCE).then(|| format!("announced in the DHT after {secs} s"))
}

/// `listen_retrying` under an overall limit; the outcome is the error text the start reports.
pub(super) async fn listen_with_deadline<F, Fut>(
    deadline: Duration,
    listen: F,
) -> Result<(), String>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<(), DhtError>>,
{
    match tokio::time::timeout(deadline, listen_retrying(listen)).await {
        Ok(res) => res.map_err(|e| e.to_string()),
        Err(_) => Err(format!(
            "announce did not finish in {} s",
            deadline.as_secs()
        )),
    }
}

/// Whether the node refused because it is suspended (the code, not a variant, tells it).
fn is_suspended(e: &DhtError) -> bool {
    match (e, suspended()) {
        (DhtError::Backend(a), DhtError::Backend(b)) => *a == b,
        _ => false,
    }
}

/// Calls `listen` until it succeeds, fails with something other than `SUSPENDED`, or `LISTEN_TRIES` is used up.
/// `Destroyed` is final: the node is gone (for example stopped), and a retry cannot help.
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
