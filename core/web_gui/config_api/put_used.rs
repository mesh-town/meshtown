//! Step 8c of the `put()` dispatcher (`put.rs`): a site name is enabled in one network of the node only.

use axum::response::Response;

use crate::config::config_file::Settings;
use crate::web_gui::UsedElsewhere;

use super::state::ConfigState;
use super::support::field_entry;

/// A name that is new in this list must not be enabled in another network of this node (the old list of this
/// slot may keep what it already holds): otherwise 422 with a `ports.used_sites` field error.
pub(super) fn reject_used_elsewhere(
    state: &ConfigState,
    new: &Settings,
    used: &[UsedElsewhere],
) -> Result<(), Response> {
    let old = &state.file_settings.net.ports_used_sites;
    let fresh = new
        .net
        .ports_used_sites
        .iter()
        .filter(|s| !old.iter().any(|o| o.name == s.name));
    for site in fresh {
        if let Some(other) = used.iter().find(|u| u.name == site.name) {
            let text = format!(
                "site \"{}\" is already used in network \"{}\"",
                site.name, other.net
            );
            return Err(state.invalid_response(vec![field_entry("ports.used_sites", &text)]));
        }
    }
    Ok(())
}
