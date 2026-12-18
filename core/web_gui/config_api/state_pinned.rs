//! `ConfigState` paths that differ from the values at node start: restart-bound ones and ones a start flag pins.
//! A child module of `state`: it sees the private parts of `ConfigState`.

use serde_json::Value;

use super::{ConfigState, PINNED_TEXT};
use crate::config::config_file::fields;
use crate::web_gui::config_api::support::{field_entry, get_path};

impl ConfigState {
    /// Restart-bound paths not pinned by a start flag whose saved value differs from the value at start.
    pub(crate) fn pending_restart_paths(&self) -> Vec<&'static str> {
        let restart_paths = fields::restart_paths();
        self.changed_since_start(|p| {
            restart_paths.contains(&p) && !self.cli_override_paths.contains(&p)
        })
    }

    /// Paths pinned by a start flag whose saved value differs from the value at start.
    pub(crate) fn pinned_by_flag_paths(&self) -> Vec<&'static str> {
        self.changed_since_start(|p| self.cli_override_paths.contains(&p))
    }

    /// The `pinned_by_flag` list of an answer: each path with the text that explains it.
    pub(crate) fn pinned_by_flag_entries(&self) -> Vec<Value> {
        self.pinned_by_flag_paths()
            .into_iter()
            .map(|p| field_entry(p, PINNED_TEXT))
            .collect()
    }

    fn changed_since_start(&self, keep: impl Fn(&'static str) -> bool) -> Vec<&'static str> {
        let cur = self.config_doc_of(&self.file_settings);
        let boot = self.config_doc_of(&self.boot_file_settings);
        self.flag_aware_paths()
            .into_iter()
            .filter(|&p| keep(p))
            .filter(|&p| get_path(&cur, p) != get_path(&boot, p))
            .collect()
    }

    /// Editable paths, without `socks.*` when a start flag turned the proxy off (these cannot wait for a restart).
    fn flag_aware_paths(&self) -> Vec<&'static str> {
        fields::editable_paths()
            .into_iter()
            .filter(|&p| !(self.proxy_off_by_flag && p.starts_with("socks.")))
            .collect()
    }
}
