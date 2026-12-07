//! macOS: the `pf` anchor, the hold and the saved DNS around the tunnel. The files are in `unix_files`.

use std::path::Path;

pub(crate) use super::macos_hold::stop_held;
pub(super) use super::macos_hold::{rehold, wall};
pub(crate) use super::stale_dns::restore_stale_dns;
use super::state_dns;
pub(super) use super::unix_files::store;
use super::unix_files::{remember_in, restore_in, Memo, TUNNEL_STARTED};
use crate::tunnel::dns;
use crate::tunnel::service::mac;
use crate::tunnel::service::proto::DATA;

/// Before the tunnel: the DNS is copied into a file (a crash leaves it for the next start) and the wall is
/// opened, as the tunnel itself keeps the programs off the open network.
pub(super) fn remember() -> Memo {
    let memo = remember_in(Path::new(DATA), dns::backup, &TUNNEL_STARTED);
    if let Err(e) = mac::wall::open() {
        tracing::warn!("cannot open the wall: {e:#}");
    }
    memo
}

/// After the tunnel, however it ended: the DNS is put back and the file goes once the system shows the copy; a
/// hold on record shuts the wall again, for all programs when the service is stopping (`reclose` false): no hold tunnel will run to let the rest out.
pub(super) fn restore(memo: Memo, reclose: bool) {
    restore_in(
        Path::new(DATA),
        memo,
        reclose,
        (state_dns::put_dns, dns::backup),
        mac::wall::close,
    );
}

/// The network changed under the tunnel: the default route goes back into it; true when it was moved.
pub(super) fn reclaim_default() -> bool {
    super::route::reclaim_default_route()
}

/// After the tunnel: `tproxy-config` gives the default route back through the old gateway, which a network
/// change may have made stale or absent.
pub(super) fn ensure_default() {
    super::route::restore_default_route();
}
