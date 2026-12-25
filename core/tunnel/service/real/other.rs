//! Where the service does not run (neither Windows nor macOS): no filters, no record.

pub(super) use super::stubs::{
    ensure_default, open_wall, reclaim_default, rehold, remember, restore, stop_held,
    through_tunnel,
};

/// Here there are no filters; the record alone is written.
pub(super) mod wall {
    use crate::tunnel::service::fence::Record;
    use crate::tunnel::service::hold::Hold;

    /// A chosen program met the tunnel: nothing takes the path here.
    pub(crate) fn meet(_path: &str) -> bool {
        false
    }

    pub(crate) fn arm(_hold: &Hold, _record: Record) -> anyhow::Result<()> {
        Ok(())
    }

    /// The tunnel runs: the end of the tunnel shuts the wall from the record, so nothing is done here.
    pub(crate) fn follow(_hold: &Hold, _record: Record) -> anyhow::Result<()> {
        Ok(())
    }

    /// Nothing to do: there are no filters here.
    pub(crate) fn shut(_hold: &Hold) -> anyhow::Result<()> {
        Ok(())
    }

    pub(crate) fn lift(erase: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<()> {
        erase()
    }
}

/// The service does not run here: there is no record.
pub(super) mod store {
    use crate::tunnel::service::hold::Hold;

    pub(crate) fn write(_hold: Option<&Hold>) -> anyhow::Result<()> {
        anyhow::bail!("the tunnel service runs on Windows and macOS only")
    }

    pub(crate) fn read() -> Option<Hold> {
        None
    }
}
