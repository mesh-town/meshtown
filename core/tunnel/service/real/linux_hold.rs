//! Linux: the parts of the runner that call the `nftables` wall.

use std::path::Path;

use super::unix_files::{remember_in, store, Memo, TUNNEL_STARTED};
use crate::tunnel::dns;
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::linux::wall::{self as nft, HOLD_TUN};
use crate::tunnel::service::proto::DATA;
use crate::tunnel::service::unix::held;

/// The wall: shut with the record, opened without it.
pub(in crate::tunnel::service::real) mod wall {
    use crate::tunnel::service::fence::Record;
    use crate::tunnel::service::hold::Hold;

    /// A chosen program met the tunnel: nothing takes the path here.
    pub(crate) fn meet(_path: &str) -> bool {
        false
    }

    /// The record is written first: if the table cannot be loaded, the next start of the service tries again.
    pub(crate) fn arm(hold: &Hold, record: Record) -> anyhow::Result<()> {
        record(hold)?;
        super::close(hold)
    }

    /// The tunnel runs: the end of the tunnel shuts the wall from the record, so nothing is done here.
    pub(crate) fn follow(_hold: &Hold, _record: Record) -> anyhow::Result<()> {
        Ok(())
    }

    /// The service stops: the wall is shut from the record before the tunnel goes down, without a hold tunnel.
    pub(crate) fn shut(hold: &Hold) -> anyhow::Result<()> {
        super::nft::close(hold)
    }

    pub(crate) fn lift(erase: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<()> {
        super::open()?;
        erase()
    }
}

/// Shuts the wall for `hold` and starts or stops the hold tunnel (see `close_with`).
fn close(hold: &Hold) -> anyhow::Result<()> {
    super::linux::close_with(
        hold,
        nft::close,
        |h| held::blocking(|| held::start(h, HOLD_TUN)),
        || held::blocking(held::stop),
    )
}

/// Stops the hold tunnel, then takes the wall away.
fn open() -> anyhow::Result<()> {
    super::linux::open_with(|| held::blocking(held::stop), nft::open)
}

/// Before the tunnel: the DNS is copied into a file (a crash leaves it for the next start). The wall stays
/// as it is until the routes into the tunnel are up (see `open_wall`).
pub(in crate::tunnel::service::real) fn remember() -> Memo {
    remember_in(Path::new(DATA), dns::backup, &TUNNEL_STARTED)
}

/// After the routes into the tunnel are up: the wall is taken away, as the tunnel itself keeps the programs
/// off the open network.
pub(in crate::tunnel::service::real) fn open_wall() {
    if let Err(e) = nft::open() {
        tracing::warn!("cannot open the wall: {e:#}");
    }
}

/// After the tunnel, however it ended: the DNS is put back and the file goes once the system shows the copy; a
/// hold on record shuts the wall again, for all programs when the service is stopping (`reclose` false).
pub(in crate::tunnel::service::real) fn restore(memo: Memo, reclose: bool) {
    super::linux::restore_at(
        Path::new(DATA),
        memo,
        reclose,
        (dns::restore, dns::backup),
        close,
    );
}

/// The start of the node's tunnel failed: the hold on record is kept up again.
pub(in crate::tunnel::service::real) fn rehold() {
    let Some(hold) = store::read() else {
        return;
    };
    if let Err(e) = close(&hold) {
        tracing::warn!("cannot close the wall again: {e:#}");
    }
}
