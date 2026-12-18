//! Phase marks of `NodeCtl`: `mark_starting`, `mark_no_network` and `forget_node_id`.

use super::{NodeCtl, Phase};

impl NodeCtl {

    /// `NoNetwork → Starting`, leaves other phases alone. Called by `run_node_awaiting_key` before parsing
    /// the next `Switch` — "two joins in a row, the first did not parse" must not roll the phase
    /// back to `NoNetwork` in the middle of parsing the second.
    pub(crate) fn mark_starting(&self) {
        let mut st = self
            .ctl_shared
            .ctl_state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        st.start_error = None;
        if matches!(st.phase, Phase::NoNetwork) {
            st.phase = Phase::Starting;
        }
    }

    /// `Starting → NoNetwork`, leaves `Stopping` and `Up` alone (if the queue holds a `Stop` after a failed
    /// `Switch`, the "stopping" display must not change to "waiting for a network").
    pub(crate) fn mark_no_network(&self) {
        let mut st = self
            .ctl_shared
            .ctl_state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if matches!(st.phase, Phase::Starting) {
            st.phase = Phase::NoNetwork;
        }
    }

    /// Drops the remembered node id: the node has left its network.
    pub(crate) fn forget_node_id(&self) {
        let mut st = self
            .ctl_shared
            .ctl_state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        st.last_id = None;
    }
}
