//! The service's own `Runner`: the physical interface, the route memo, the tunnel, the routes back.

use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use super::platform::{
    ensure_default, open_wall, reclaim_default, rehold, remember, restore, stop_held, store,
    through_tunnel, wall,
};
use super::routes_up::{wait_routes, LIMIT, POLL};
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

/// The tunnel runs while, beside it, the service waits for the routes into it; only then the wall is taken away
/// and the start is reported (`ready`). If the tunnel ends first, the wall stays and `ready` is not called. If
/// the routes do not appear in time, the wall goes and `ready` follows all the same.
async fn serve_with(
    tunnel: impl std::future::Future<Output = anyhow::Result<()>>,
    routes: impl std::future::Future<Output = bool>,
    open_wall: impl FnOnce(),
    ready: impl FnOnce(),
) -> anyhow::Result<()> {
    let mut tunnel = std::pin::pin!(tunnel);
    let opening = async {
        if !routes.await {
            tracing::warn!("the routes into the tunnel did not appear in time");
        }
        open_wall();
        ready();
    };
    tokio::select! {
        biased;
        outcome = &mut tunnel => return outcome,
        () = opening => {}
    }
    tunnel.await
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
        let outcome = serve_with(
            tunnel_until(run.socks, run.apps, Arc::new(wall::meet), stop),
            wait_routes(through_tunnel, POLL, LIMIT),
            open_wall,
            || up.ready(iface),
        )
        .await;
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
        wall::follow(hold, Box::new(|record| store::write(Some(record))))?;
        store::write(Some(hold))
    }

    fn saved_hold(&self) -> Option<Hold> {
        store::read()
    }
}

#[cfg(test)]
#[path = "runner_tests.rs"]
mod tests;
