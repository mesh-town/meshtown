//! The platform hooks of the service's runner that do nothing outside macOS: Windows and the other systems share them.

use crate::tunnel::win_route::{self, RouteMemo};

pub(super) fn remember() -> RouteMemo {
    win_route::remember()
}

/// There is no wall to take away here.
pub(super) fn open_wall() {}

/// The routes are not probed here: the tunnel counts as up.
pub(super) fn through_tunnel() -> bool {
    true
}

/// Without a hold tunnel there is nothing to stop.
pub(super) fn stop_held() -> anyhow::Result<()> {
    Ok(())
}

/// Nothing is held up again.
pub(super) fn rehold() {}

/// The route is not taken back by the service here.
pub(super) fn reclaim_default() -> bool {
    false
}

/// Nothing to check after the tunnel.
pub(super) fn ensure_default() {}

pub(super) fn restore(memo: RouteMemo, _reclose: bool) {
    win_route::restore(memo);
}
