//! Two-phase dial: the direct attempt first, the attempt through a relay when it fails or runs out of time.
//! The limit of the last phase grows when the member has answered and the punch to it can be slow.

use super::dial_stages::Stage;
use super::slots::DialSlot;
use crate::transport::net::error::{NetError, NetResult};
use crate::transport::net::stream::BoxFuture;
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

    /// The time added at the end of the normal limit, when the stage says then that the punch is slow.
    fn extension(&self) -> Option<(Duration, &DialSlot)> {
        let slow = self.stage.as_ref().is_some_and(Stage::slow_punch);
        let (long, slot) = self.slow.as_ref().filter(|_| slow)?;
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

/// The direct phase under `direct_limit`; its success is returned and the relay phase is never polled.
/// `Closed` ends the dial. Any other failure starts the relay phase under `relay_limit`; when both fail,
/// both errors are joined into one `Other`. It says that the member answered if either error does. Without a
/// direct phase the relay error is returned.
pub(super) async fn direct_then_relay<'a, T>(
    direct: Option<BoxFuture<'a, NetResult<T>>>,
    direct_limit: impl Into<Limit>,
    relay: Option<BoxFuture<'a, NetResult<T>>>,
    relay_limit: impl Into<Limit>,
) -> NetResult<(T, Phase)> {
    let Some(direct) = direct else {
        return only_relay(relay, relay_limit).await;
    };
    let first = match limited(direct, direct_limit).await {
        Ok(done) => return Ok((done, Phase::Direct)),
        Err(NetError::Closed) => return Err(NetError::Closed),
        Err(first) => first,
    };
    let Some(relay) = relay else {
        return Err(first);
    };
    let second = limited(relay, relay_limit).await;
    second
        .map(|done| (done, Phase::Relay))
        .map_err(|relay_err| {
            let answered = first.member_answered() || relay_err.member_answered();
            failure(format!("{first}; through a relay: {relay_err}"), answered)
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
