//! Off Windows the service does not run (yet): no filters, no record.

use crate::tunnel::win_route::{self, RouteMemo};

pub(super) fn remember() -> RouteMemo {
    win_route::remember()
}

/// Off macOS there is no hold tunnel: nothing to stop.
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

pub(super) fn restore(memo: RouteMemo, _failed: bool, _reclose: bool) {
    win_route::restore(memo);
}

/// Off Windows there are no filters; the record alone is written.
pub(super) mod wall {
    use crate::tunnel::service::fence::Record;
    use crate::tunnel::service::hold::Hold;

    pub(crate) fn arm(_hold: &Hold, _record: Record) -> anyhow::Result<()> {
        Ok(())
    }

    pub(crate) fn lift(erase: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<()> {
        erase()
    }
}

/// Off Windows the service does not run: there is no record.
pub(super) mod store {
    use crate::tunnel::service::hold::Hold;

    pub(crate) fn write(_hold: Option<&Hold>) -> anyhow::Result<()> {
        anyhow::bail!("the tunnel service runs on Windows only")
    }

    pub(crate) fn read() -> Option<Hold> {
        None
    }
}
