//! Installing and removing the service on macOS.

use crate::tunnel::service::command::ONLY_WINDOWS;

pub(crate) fn install(_user: &str) -> anyhow::Result<()> {
    anyhow::bail!(ONLY_WINDOWS)
}

pub(crate) fn uninstall() -> anyhow::Result<()> {
    anyhow::bail!(ONLY_WINDOWS)
}
