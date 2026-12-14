//! The controller's writer of the used site names: the list in the effective settings goes into the
//! directory of the process proxy, so the guest side sees the same names as the settings.
//!
//! The write happens while the caller holds `ctl_state`; two writers cannot swap their lists.

use super::state::NodeCtl;
use super::state::NodeCtlState;

impl NodeCtl {
    /// Writes the list of used names from `st` into the proxy directory. Without a seat or a front there is
    /// nothing to write. A network that left the process stays out (the directory refuses it).
    pub(super) fn publish_used_sites(&self, st: &NodeCtlState) {
        let Some((id, seat)) = self.proxy.get() else {
            return;
        };
        let Some(front) = seat.front() else {
            return;
        };
        front
            .nets()
            .set_used_sites(id, &st.effective_settings.net.ports_used_sites);
    }
}

#[cfg(test)]
#[path = "used_sites_link_tests.rs"]
mod tests;
