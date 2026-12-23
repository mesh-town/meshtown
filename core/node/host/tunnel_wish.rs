//! The tunnel control's view of the main settings file: the wish `tunnel.enabled` written as "off".

use std::sync::Arc;

use super::slots::HostSlots;
use crate::node::node_ctl::SavedWish;
use crate::web_gui::HostControl;

impl SavedWish for Arc<HostSlots> {
    /// Writes `tunnel.enabled = false` to the main slot's file. A file that says so already is left alone.
    fn save_off(&self) -> Result<(), String> {
        let main = self.main_slot();
        let mut state = main.config.lock().unwrap_or_else(|e| e.into_inner());
        let off = |s: &mut crate::config::config_file::Settings| s.process.tunnel_enabled = false;
        state.rewrite_settings(main.node.as_ref(), off).map(|_| ())
    }
}

#[cfg(test)]
#[path = "tunnel_wish_tests.rs"]
mod tests;
