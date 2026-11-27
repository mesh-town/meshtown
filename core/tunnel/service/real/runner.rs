//! The service's own `Runner`: the physical interface, the route memo, the tunnel, the routes back.

use tokio_util::sync::CancellationToken;

use super::platform::{rehold, remember, restore, stop_held, store, wall};
use super::Process;
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::session::{Run, Runner, Up};
use crate::tunnel::{guard, run::tunnel_until};

/// The system: what the service uses outside tests.
pub(crate) struct SystemRunner;

impl Runner for SystemRunner {
    type Owner = Process;

    fn owner(&self, pid: u32) -> Option<Process> {
        Process::open(pid)
    }

    async fn run(&self, run: Run, stop: CancellationToken, up: Up) -> anyhow::Result<()> {
        crate::node::output::spawn_blocking(stop_held).await??;
        let iface = match guard::physical_iface().await {
            Ok(iface) => iface,
            Err(e) => {
                crate::node::output::spawn_blocking(rehold).await?;
                return Err(e.into());
            }
        };
        let memo = remember();
        up.ready(iface);
        let outcome = tunnel_until(run.socks, run.apps, stop).await;
        restore(memo, outcome.is_err());
        outcome
    }

    async fn refresh(&self, previous: String) -> String {
        guard::refreshed_iface(&previous).await
    }

    fn hold(&self, hold: Option<&Hold>) -> anyhow::Result<()> {
        let Some(hold) = hold else {
            return wall::lift(|| store::write(None));
        };
        wall::arm(hold, Box::new(|record| store::write(Some(record))))?;
        store::write(Some(hold))
    }

    fn saved_hold(&self) -> Option<Hold> {
        store::read()
    }
}
