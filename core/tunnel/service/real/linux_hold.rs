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

    /// The record is written first: if the table cannot be loaded, the next start of the service tries again.
    pub(crate) fn arm(hold: &Hold, record: Record) -> anyhow::Result<()> {
        record(hold)?;
        super::close(hold)
    }

    pub(crate) fn lift(erase: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<()> {
        super::open()?;
        erase()
    }
}

/// Shuts the wall for `hold`. With programs on the list the hold tunnel starts after it (its device is let out by
/// the wall); without them it stops, as the wall for all programs blocks its way out.
fn close(hold: &Hold) -> anyhow::Result<()> {
    nft::close(hold)?;
    if hold.apps.is_empty() {
        if let Err(e) = held::blocking(held::stop) {
            tracing::warn!("cannot stop the hold tunnel: {e:#}");
        }
        return Ok(());
    }
    held::blocking(|| held::start(hold, HOLD_TUN));
    Ok(())
}

/// Stops the hold tunnel, then takes the wall away.
fn open() -> anyhow::Result<()> {
    held::blocking(held::stop)?;
    nft::open()
}

/// Before the tunnel: the DNS is copied into a file (a crash leaves it for the next start) and the wall is
/// opened, as the tunnel itself keeps the programs off the open network.
pub(in crate::tunnel::service::real) fn remember() -> Memo {
    let memo = remember_in(Path::new(DATA), dns::backup, &TUNNEL_STARTED);
    if let Err(e) = nft::open() {
        tracing::warn!("cannot open the wall: {e:#}");
    }
    memo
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
