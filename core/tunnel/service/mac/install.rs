//! Installing and removing the service on macOS: the decisions are in `unix::install`; here are the LaunchDaemon
//! plist and the system side (`install_sys.rs`).

use crate::tunnel::service::proto::PLIST;
use crate::tunnel::service::unix::install::{install_with, uninstall_with};

#[path = "plist.rs"]
mod plist;
#[path = "install_sys.rs"]
mod sys;

pub(in crate::tunnel) use sys::check_helper_dir;

/// The folder above the data folders of the service: it is not root's alone, so `secured_dirs` stops below it.
pub(super) const TOP: &str = "/Library/Application Support";

pub(crate) fn install(user: &str) -> anyhow::Result<()> {
    install_with(&mut sys::Sys, user, plist::plist_text)
}

pub(crate) fn uninstall() -> anyhow::Result<()> {
    uninstall_with(&mut sys::Sys, PLIST, TOP)
}
