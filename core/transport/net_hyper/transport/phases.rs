//! Two-phase dial: the direct attempt first, the attempt through a relay when it fails or runs out of time.

use super::dial_stages::Stage;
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
}

impl Limit {
    pub(super) fn named(time: Duration, stage: Stage) -> Self {
        let stage = Some(stage);
        Limit { time, stage }
    }

    /// Adds the outcome of the stage to the error. `Closed` stays as it is: callers match it.
    fn name(&self, error: NetError) -> NetError {
        match (&self.stage, error) {
            (_, NetError::Closed) => NetError::Closed,
            (None, error) => error,
            (Some(stage), error) => {
                NetError::Other(anyhow::anyhow!("{error} ({})", stage.outcome()))
            }
        }
    }
}

impl From<Duration> for Limit {
    fn from(time: Duration) -> Self {
        Limit { time, stage: None }
    }
}

/// Runs `attempt` under `limit`; a missed limit is `Timeout`. A failure names the stage of the limit.
pub(super) async fn limited<T>(
    attempt: BoxFuture<'_, NetResult<T>>,
    limit: impl Into<Limit>,
) -> NetResult<T> {
    let limit = limit.into();
    let done = timeout(limit.time, attempt).await;
    done.unwrap_or(Err(NetError::Timeout))
        .map_err(|e| limit.name(e))
}

/// The direct phase under `direct_limit`; its success is returned and the relay phase is never polled.
/// `Closed` ends the dial. Any other failure starts the relay phase under `relay_limit`; when both fail,
/// both errors are joined into one `Other`. Without a direct phase the relay error is returned.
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
            NetError::Other(anyhow::anyhow!("{first}; through a relay: {relay_err}"))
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
