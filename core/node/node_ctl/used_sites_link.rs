//! The controller's link to the used site names: the list in the effective settings goes into the
//! directory of the process proxy, so the guest side sees the same names as the settings; the snapshot reads
//! the rows back with the reason of their last refusal.
//!
//! The write happens while the caller holds `ctl_state`; two writers cannot swap their lists.

use super::snapshot;
use super::state::NodeCtl;
use super::state::NodeCtlState;
use crate::node::RunningNode;
use crate::ports_sharing::sites::UsedSite;
use crate::web_gui::NodeSnapshot;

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

    /// The names the controller holds now, with the ones enabled since the node started. A restart that cannot
    /// read the settings file keeps them.
    pub(crate) fn used_sites_now(&self) -> Vec<UsedSite> {
        let st = self.ctl_shared.ctl_state.lock();
        let st = st.unwrap_or_else(|e| e.into_inner());
        st.effective_settings.net.ports_used_sites.clone()
    }

    /// Marks the used names in `ports.network_sites` and adds the used names that have no record. Without a seat
    /// or a front the rows stay as the collection built them.
    pub(super) fn overlay_network_sites(
        &self,
        snap: &mut NodeSnapshot,
        node: Option<&RunningNode>,
    ) {
        let Some((id, seat)) = self.proxy.get() else {
            return;
        };
        let Some(front) = seat.front() else {
            return;
        };
        let used = front.nets().used_rows(id);
        let names = node.map(|n| n.members.names()).unwrap_or_default();
        let online = node.map(|n| n.members.ids()).unwrap_or_default();
        let rows = &mut snap.ports.network_sites;
        snapshot::overlay_network_sites(rows, &used, &names, &online);
    }
}

#[cfg(test)]
#[path = "used_sites_link_tests.rs"]
mod tests;
