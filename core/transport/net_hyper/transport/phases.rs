//! Two-phase dial: the direct attempt first. The attempt through a relay starts when the direct one fails, or
//! runs beside it after `RELAY_DELAY`; the first success wins.
//! The limit of the last phase grows when the member has answered and the punch to it can be slow.
//!
//! A member has one punch place. A direct phase that punches slowly at `RELAY_DELAY` therefore ends there, so
//! that the relay phase gets the place. Any other direct phase goes on but starts no slow punch.

use super::dial_stages::Stage;
use super::slots::DialSlot;
use super::{DIRECT_LIMIT, RELAY_DELAY};
use crate::transport::net::error::{NetError, NetResult};
use crate::transport::net::stream::BoxFuture;
use std::future::{ready, Future};
use std::pin::Pin;
use std::time::Duration;
use tokio::time::timeout;

/// Which phase produced the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Direct,
    Relay,
}

/// The time a phase may take, and the stage that its failure names.
#[derive(Clone)]
pub(super) struct Limit {
    time: Duration,
    stage: Option<Stage>,
    /// The limit from the start of the phase for a slow punch of `stage`, and the slot of the dial.
    slow: Option<(Duration, DialSlot)>,
}

impl Limit {
    pub(super) fn named(time: Duration, stage: Stage) -> Self {
        let stage = Some(stage);
        let slow = None;
        Limit { time, stage, slow }
    }

    /// Lets a slow punch of the stage run until `long` from the start of the phase. For the added time the
    /// dial moves `slot` to a slow slot.
    pub(super) fn or_slow_punch(self, long: Duration, slot: DialSlot) -> Self {
        let slow = Some((long, slot));
        Limit { slow, ..self }
    }

    /// The same limit with `more` time, for the normal punch and for the slow one.
    fn longer(self, more: Duration) -> Self {
        let slow = self.slow.map(|(long, slot)| (long + more, slot));
        let time = self.time + more;
        Limit { time, slow, ..self }
    }

    fn slow_punch(&self) -> bool {
        self.stage.as_ref().is_some_and(Stage::slow_punch)
    }

    fn leave_slow_punch(&self) {
        if let Some(stage) = &self.stage {
            stage.leave_slow_punch();
        }
    }

    /// The time added at the end of the normal limit, when the stage says then that the punch is slow.
    fn extension(&self) -> Option<(Duration, &DialSlot)> {
        let (long, slot) = self.slow.as_ref().filter(|_| self.slow_punch())?;
        Some((long.checked_sub(self.time)?, slot))
    }

    async fn run<T>(&self, mut attempt: BoxFuture<'_, NetResult<T>>) -> NetResult<T> {
        if let Ok(out) = timeout(self.time, &mut attempt).await {
            return out;
        }
        let Some((more, slot)) = self.extension() else {
            return Err(NetError::Timeout);
        };
        slot.move_to_slow();
        timeout(more, attempt)
            .await
            .unwrap_or(Err(NetError::Timeout))
    }

    /// Adds the outcome of the stage to the error. `Closed` stays as it is: callers match it.
    fn name(&self, error: NetError) -> NetError {
        match (&self.stage, error) {
            (_, NetError::Closed) => NetError::Closed,
            (None, error) => error,
            (Some(stage), error) => {
                failure(format!("{error} ({})", stage.outcome()), stage.answered())
            }
        }
    }
}

impl From<Duration> for Limit {
    fn from(time: Duration) -> Self {
        Limit {
            time,
            stage: None,
            slow: None,
        }
    }
}

/// The `Other` error with `text`; `answered` marks that the member answered.
fn failure(text: String, answered: bool) -> NetError {
    match answered {
        true => NetError::answered(text),
        false => NetError::Other(anyhow::anyhow!(text)),
    }
}

/// Runs `attempt` under `limit`; a missed limit is `Timeout`. A failure names the stage of the limit.
pub(super) async fn limited<T>(
    attempt: BoxFuture<'_, NetResult<T>>,
    limit: impl Into<Limit>,
) -> NetResult<T> {
    let limit = limit.into();
    let done = limit.run(attempt).await;
    done.map_err(|e| limit.name(e))
}

/// The direct phase under `direct_limit`; a success within `RELAY_DELAY` is returned and the relay phase is
/// never polled. A failure within that time starts the relay phase under `relay_limit`. After `RELAY_DELAY`
/// the two phases overlap. `Closed` of the direct phase ends the dial. When both phases fail, both errors are
/// joined into one `Other`. It says that the member answered if either error does. Without a direct phase the
/// relay error is returned; without a relay phase the direct one runs to its limit.
pub(super) async fn direct_then_relay<'a, T>(
    direct: Option<BoxFuture<'a, NetResult<T>>>,
    direct_limit: impl Into<Limit>,
    relay: Option<BoxFuture<'a, NetResult<T>>>,
    relay_limit: impl Into<Limit>,
) -> NetResult<(T, Phase)> {
    let Some(direct) = direct else {
        return only_relay(relay, relay_limit).await;
    };
    let Some(relay) = relay else {
        let done = limited(direct, direct_limit).await;
        return done.map(|done| (done, Phase::Direct));
    };
    let (direct_limit, relay_limit) = (direct_limit.into(), relay_limit.into());
    let mut direct = Box::pin(limited(direct, direct_limit.clone()));
    match timeout(RELAY_DELAY, &mut direct).await {
        Ok(done) => after_direct(done, limited(relay, relay_limit)).await,
        Err(_) => overlap(direct, direct_limit, relay, relay_limit).await,
    }
}

/// The direct phase is silent after `RELAY_DELAY`: the relay phase starts, with the time that it starts early
/// added to its limit.
async fn overlap<T>(
    direct: Pin<Box<impl Future<Output = NetResult<T>>>>,
    direct_limit: Limit,
    relay: BoxFuture<'_, NetResult<T>>,
    relay_limit: Limit,
) -> NetResult<(T, Phase)> {
    let relay = limited(relay, relay_limit.longer(DIRECT_LIMIT - RELAY_DELAY));
    if direct_limit.slow_punch() {
        // The drop frees the punch place before the first poll of the relay phase.
        drop(direct);
        return after_direct(Err(direct_limit.name(NetError::Timeout)), relay).await;
    }
    direct_limit.leave_slow_punch();
    side_by_side(direct, Box::pin(relay)).await
}

/// The first success wins and the other phase is dropped; the direct phase wins a tie.
async fn side_by_side<T>(
    mut direct: Pin<Box<impl Future<Output = NetResult<T>>>>,
    mut relay: Pin<Box<impl Future<Output = NetResult<T>>>>,
) -> NetResult<(T, Phase)> {
    tokio::select! {
        biased;
        done = &mut direct => after_direct(done, relay).await,
        done = &mut relay => match done {
            Ok(done) => Ok((done, Phase::Relay)),
            Err(e) => after_direct(direct.await, ready(Err(e))).await,
        },
    }
}

/// The result of the dial when the direct phase has ended; `relay` gives the outcome of the relay phase.
async fn after_direct<T>(
    direct: NetResult<T>,
    relay: impl Future<Output = NetResult<T>>,
) -> NetResult<(T, Phase)> {
    let first = match direct {
        Ok(done) => return Ok((done, Phase::Direct)),
        Err(NetError::Closed) => return Err(NetError::Closed),
        Err(first) => first,
    };
    relay
        .await
        .map(|done| (done, Phase::Relay))
        .map_err(|second| {
            let answered = first.member_answered() || second.member_answered();
            failure(format!("{first}; through a relay: {second}"), answered)
        })
}

async fn only_relay<T>(
    relay: Option<BoxFuture<'_, NetResult<T>>>,
    relay_limit: impl Into<Limit>,
) -> NetResult<(T, Phase)> {
    let Some(relay) = relay else {
        return Err(NetError::NoRoute);
    };
    limited(relay, relay_limit)
        .await
        .map(|done| (done, Phase::Relay))
}

#[cfg(test)]
#[path = "phases_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "phases_slot_tests.rs"]
mod slot_tests;

#[cfg(test)]
#[path = "phases_overlap_tests.rs"]
mod overlap_tests;
