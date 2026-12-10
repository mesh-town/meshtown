//! The service's own `Runner`: the physical interface, the route memo, the tunnel, the routes back.

use tokio_util::sync::CancellationToken;

use super::platform::{
    ensure_default, reclaim_default, rehold, remember, restore, stop_held, store, wall,
};
use super::Process;
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::session::{Run, Runner, Up};
use crate::tunnel::{guard, run::tunnel_until};

/// The start of the node's tunnel: the hold tunnel stops first (its device would count as another tunnel);
/// if the interface cannot be found then, the hold is put up again and the error is the start's.
async fn take_over(
    stop_held: impl FnOnce() -> anyhow::Result<()> + Send + 'static,
    iface: impl std::future::Future<Output = anyhow::Result<String>>,
    rehold: impl FnOnce() + Send + 'static,
) -> anyhow::Result<String> {
    if let Err(e) = crate::node::output::spawn_blocking(stop_held).await? {
        crate::node::output::spawn_blocking(rehold).await?;
        return Err(e);
    }
    match iface.await {
        Ok(iface) => Ok(iface),
        Err(e) => {
            crate::node::output::spawn_blocking(rehold).await?;
            Err(e)
        }
    }
}

/// After a network change: the default route goes back into the tunnel first, then the interface is read.
async fn refresh_with(
    reclaim: impl FnOnce() -> bool + Send + 'static,
    iface: impl std::future::Future<Output = String>,
) -> String {
    if let Ok(true) = crate::node::output::spawn_blocking(reclaim).await {
        crate::node::output::say("route", "the default route went back into the tunnel");
    }
    iface.await
}

/// The end of the tunnel: the routes and the DNS are put back, then the default route is made sure of.
async fn wind_down(restore: impl FnOnce(), ensure: impl FnOnce() + Send + 'static) {
    restore();
    let _ = crate::node::output::spawn_blocking(ensure).await;
}

/// The system: what the service uses outside tests.
pub(crate) struct SystemRunner;

impl Runner for SystemRunner {
    type Owner = Process;

    fn owner(&self, pid: u32) -> Option<Process> {
        Process::open(pid)
    }

    async fn run(&self, run: Run, stop: CancellationToken, up: Up) -> anyhow::Result<()> {
        let iface = take_over(
            stop_held,
            async { Ok(guard::physical_iface().await?) },
            rehold,
        )
        .await?;
        let memo = remember();
        up.ready(iface);
        let outcome = tunnel_until(run.socks, run.apps, stop).await;
        let reclose = !up.closing();
        wind_down(|| restore(memo, reclose), ensure_default).await;
        outcome
    }

    async fn refresh(&self, previous: String) -> String {
        refresh_with(reclaim_default, guard::refreshed_iface(&previous)).await
    }

    fn hold(&self, hold: Option<&Hold>) -> anyhow::Result<()> {
        let Some(hold) = hold else {
            return wall::lift(|| store::write(None));
        };
        wall::arm(hold, Box::new(|record| store::write(Some(record))))?;
        store::write(Some(hold))
    }

    fn save_hold(&self, hold: &Hold) -> anyhow::Result<()> {
        store::write(Some(hold))
    }

    fn saved_hold(&self) -> Option<Hold> {
        store::read()
    }
}

#[cfg(test)]
#[path = "runner_tests.rs"]
mod tests;
