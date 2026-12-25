//! What a session works through: the `Owner` and `Runner` traits, the `Run` request and the `Up` signal.

use std::future::Future;
use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use super::super::hold::Hold;
use crate::tunnel::apps::LiveList;

/// A program whose life is watched; the handle stays valid as long as the value lives (a pid may be reused).
pub(crate) trait Owner: Send + Sync + 'static {
    fn alive(&self) -> bool;
}

/// What to bring up.
pub(crate) struct Run {
    pub(crate) socks: u16,
    pub(crate) apps: LiveList,
    /// The programs stay offline while the tunnel is not up: the service arms the protection first.
    pub(crate) hold: bool,
}

/// Tells the session that the run found the physical interface and is going up.
#[derive(Clone)]
pub(crate) struct Up {
    pub(super) ready: Arc<dyn Fn(String) + Send + Sync>,
    pub(super) closing: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl Up {
    pub(crate) fn ready(&self, iface: String) {
        (self.ready)(iface)
    }

    /// The service is stopping: nothing is to be set up again after the tunnel.
    pub(crate) fn closing(&self) -> bool {
        (self.closing)()
    }
}

/// What the session works through: the system in the service, a fake in tests.
pub(crate) trait Runner: Send + Sync + 'static {
    type Owner: Owner;
    /// The handle of the program with this pid; none if it cannot be had.
    fn owner(&self, pid: u32) -> Option<Self::Owner>;
    /// The tunnel from start to the end of the run; ends when `stop` is cancelled, takes everything down first.
    fn run(
        &self,
        run: Run,
        stop: CancellationToken,
        up: Up,
    ) -> impl Future<Output = anyhow::Result<()>> + Send;
    /// The physical interface again, `previous` if it cannot be found.
    fn refresh(&self, previous: String) -> impl Future<Output = String> + Send;
    /// `Some`: arm the protection of the programs (again) and record it; `None`: lift it and erase the record.
    fn hold(&self, hold: Option<&Hold>) -> anyhow::Result<()>;
    /// Writes the record while the tunnel runs. Where the protection stands beside the tunnel (Windows), it takes
    /// the record too; no wall is shut.
    fn save_hold(&self, hold: &Hold) -> anyhow::Result<()>;
    /// The record of the protection; none if there is none or it cannot be read.
    fn saved_hold(&self) -> Option<Hold>;
}
