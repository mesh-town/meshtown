//! The clipboard tools of this OS in order of attempts.

use meshtown_core::tray::ClipboardTool;

pub(crate) const TOOLS: &[ClipboardTool] = &[("pbcopy", &[])];

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
