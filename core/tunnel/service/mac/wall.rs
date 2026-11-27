//! The protection of the VPN apps' traffic on macOS.

use crate::tunnel::service::hold::Hold;

pub(crate) fn close(_hold: &Hold) -> anyhow::Result<()> {
    Ok(())
}

pub(crate) fn open() -> anyhow::Result<()> {
    Ok(())
}
