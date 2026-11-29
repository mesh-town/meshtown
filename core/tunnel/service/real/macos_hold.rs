//! macOS: the record of the protection (the hold) and the `pf` wall it keeps shut.

use std::path::Path;

use super::macos::{read_file, write_file};
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::mac;
use crate::tunnel::service::proto::DATA;

/// The name of the file with the hold.
const HOLD_FILE: &str = "hold";

/// The `pf` anchor: shut with the record, opened without it.
pub(super) mod wall {
    use super::mac;
    use crate::tunnel::service::fence::Record;
    use crate::tunnel::service::hold::Hold;

    /// The record is written first: if the anchor cannot be loaded, the next start of the service tries again.
    pub(crate) fn arm(hold: &Hold, record: Record) -> anyhow::Result<()> {
        record(hold)?;
        mac::wall::close(hold)
    }

    pub(crate) fn lift(erase: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<()> {
        mac::wall::open()?;
        erase()
    }
}

/// Stops the hold tunnel of the service before the tunnel of the node starts; none running is fine.
pub(super) fn stop_held() -> anyhow::Result<()> {
    mac::held::stop()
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

/// The record of the protection: the file `hold` of the data directory.
pub(super) mod store {
    use std::path::Path;

    use super::{read_file, write_file, Hold, DATA, HOLD_FILE};

    pub(crate) fn write(hold: Option<&Hold>) -> anyhow::Result<()> {
        Ok(write_in(Path::new(DATA), hold)?)
    }

    /// The record; one that cannot be read is erased and counts as none.
    pub(crate) fn read() -> Option<Hold> {
        read_in(Path::new(DATA))
    }

    pub(in crate::tunnel::service::real) fn write_in(
        dir: &Path,
        hold: Option<&Hold>,
    ) -> std::io::Result<()> {
        let path = dir.join(HOLD_FILE);
        match hold {
            Some(hold) => write_file(&path, hold),
            None => match std::fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
        }
    }

    pub(in crate::tunnel::service::real) fn read_in(dir: &Path) -> Option<Hold> {
        let path = dir.join(HOLD_FILE);
        if !path.exists() {
            return None;
        }
        let decoded = read_file::<Hold>(&path);
        if decoded.is_none() {
            tracing::warn!("the record of the protection cannot be read; erased");
            let _ = std::fs::remove_file(&path);
        }
        decoded
    }
}

#[cfg(test)]
#[path = "macos_hold_tests.rs"]
mod tests;
