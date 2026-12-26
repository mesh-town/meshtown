//! Waiting for the outcome of the server announcement.

use super::HyperTransport;
use crate::transport::net::error::{NetError, NetResult};
use std::future::Future;
use std::time::Duration;
use tokio::time::sleep;

impl HyperTransport {
    /// Waits for the `listen` outcome: the announcement is made or the reason why not.
    pub async fn wait_listen_outcome(&self) -> NetResult<()> {
        let mut rx = self.listen_outcome.subscribe();
        let done = rx.wait_for(|state| state.is_some()).await;
        let state = done.map_err(|_| NetError::Closed)?.clone();
        state
            .unwrap_or(Ok(()))
            .map_err(|e| NetError::Other(anyhow::anyhow!(e)))
    }

    /// Waits for the outcome, but no longer than `limit` while dials are open: `true` — announced, `false` —
    /// the announcement still goes on. With held dials it waits on, as dialing cannot begin anyway.
    pub(crate) async fn announced_within(&self, limit: Duration) -> NetResult<bool> {
        outcome_or_go_on(self.wait_listen_outcome(), self.ctx.dials_open(), limit).await
    }
}

/// The outcome if it comes first; `false` once `limit` has passed and `dials_open` is done.
async fn outcome_or_go_on(
    outcome: impl Future<Output = NetResult<()>>,
    dials_open: impl Future<Output = ()>,
    limit: Duration,
) -> NetResult<bool> {
    let go_on = async {
        sleep(limit).await;
        dials_open.await;
    };
    tokio::select! {
        biased;
        res = outcome => res.map(|()| true),
        () = go_on => Ok(false),
    }
}

#[cfg(test)]
#[path = "listen_wait_tests.rs"]
mod tests;
