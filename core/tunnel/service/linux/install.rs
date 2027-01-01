//! Installing and removing the service on Linux: the decisions are in `unix::install`; here are the unit text
//! and the system side (`install_sys.rs`).

use super::install_sys as sys;
pub(in crate::tunnel) use super::install_sys::check_helper_dir;
use super::unit::unit_text;
use crate::tunnel::service::proto::UNIT;
use crate::tunnel::service::unix::install::{install_with, uninstall_with};

/// The folder above the data folder of the service: it is root's already, so `secured_dirs` stops below it.
pub(super) const TOP: &str = "/var/lib";

pub(crate) fn install(user: &str) -> anyhow::Result<()> {
    install_with(&mut sys::Sys, user, unit_text)
}

pub(crate) fn uninstall() -> anyhow::Result<()> {
    uninstall_with(&mut sys::Sys, UNIT, TOP)
}
