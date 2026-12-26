//! macOS: the `pf` wall that the record of the protection (the hold) keeps shut.

use super::unix_files::store;
use crate::tunnel::service::{mac, unix};

/// The `pf` anchor: shut with the record, opened without it.
pub(super) mod wall {
    use super::mac;
    use crate::tunnel::service::fence::Record;
    use crate::tunnel::service::hold::Hold;

    /// A chosen program met the tunnel: nothing takes the path here.
    pub(crate) fn meet(_path: &str) -> bool {
        false
    }

    /// The record is written first: if the anchor cannot be loaded, the next start of the service tries again.
    pub(crate) fn arm(hold: &Hold, record: Record) -> anyhow::Result<()> {
        record(hold)?;
        mac::wall::close(hold)
    }

    /// The tunnel runs: the end of the tunnel shuts the wall from the record, so nothing is done here.
    pub(crate) fn follow(_hold: &Hold, _record: Record) -> anyhow::Result<()> {
        Ok(())
    }

    /// The service stops: the anchor is loaded from the record before the tunnel goes down; the hold tunnel
    /// starts after it (`restore`).
    pub(crate) fn shut(hold: &Hold) -> anyhow::Result<()> {
        mac::wall::shut(hold)
    }

    pub(crate) fn lift(erase: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<()> {
        mac::wall::open()?;
        erase()
    }
}

/// Stops the hold tunnel of the service before the tunnel of the node starts; none running is fine.
pub(crate) fn stop_held() -> anyhow::Result<()> {
    unix::held::stop()
}

/// The start of the node's tunnel failed: the hold on record is kept up again (the tail of `restore`).
pub(super) fn rehold() {
    let Some(hold) = store::read() else {
        return;
    };
    if let Err(e) = mac::wall::close(&hold) {
        tracing::warn!("cannot close the wall again: {e:#}");
    }
}
