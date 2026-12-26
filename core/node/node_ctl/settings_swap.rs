//! Replaces the effective settings as a whole: after a restart has read the file, and on leaving a network.

use std::sync::MutexGuard;

use crate::config::config_file::Settings;
use crate::ports_sharing::types::Audience;

use super::state::{NodeCtl, NodeCtlState};

impl NodeCtl {
    /// After a successful `reload`: the effective settings are replaced with the new ones, deferred live
    /// paths are dropped (the new node is not up yet — there is nothing to apply them to).
    pub(crate) fn replace_effective_settings(&self, settings: &Settings) {
        self.replace_under_lock(self.lock_for_swap(), settings);
    }

    /// Who may read the log now. The page changes it live, so a copy from the start of the cycle can be old.
    pub(crate) fn log_readers_now(&self) -> Option<Audience> {
        self.lock_for_swap()
            .effective_settings
            .net
            .log_readers
            .clone()
    }

    /// How many times the page has changed the live settings. Take it before the file is read.
    pub(crate) fn live_edits(&self) -> u64 {
        self.lock_for_swap().live_edits
    }

    /// `replace_effective_settings`, unless the page has changed the settings since `live_edits` returned
    /// `edits`: then changes nothing and returns `false`, and the caller reads the file again.
    pub(crate) fn replace_unless_edited(&self, settings: &Settings, edits: u64) -> bool {
        let st = self.lock_for_swap();
        if st.live_edits != edits {
            return false;
        }
        self.replace_under_lock(st, settings);
        true
    }

    fn replace_under_lock(&self, mut st: MutexGuard<'_, NodeCtlState>, settings: &Settings) {
        st.effective_settings = settings.clone();
        st.pending.clear();
        self.publish_used_sites(&st);
    }

    fn lock_for_swap(&self) -> MutexGuard<'_, NodeCtlState> {
        self.ctl_shared
            .ctl_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }
}
