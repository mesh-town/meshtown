//! The service's own `Runner`; what differs by platform is in one module per platform.

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
mod pid;
mod runner;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
use other as platform;
#[cfg(windows)]
use windows as platform;

#[cfg(not(windows))]
pub(crate) use pid::Process;
#[cfg_attr(not(windows), allow(unused_imports))]
pub(crate) use runner::SystemRunner;
#[cfg(windows)]
pub(crate) use windows::Process;
