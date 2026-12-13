//! The announcer of own sites: starts it in the node's tasks, next to the announcer of ports.

use crate::ports_sharing::sites::{run_site_announce, SitesDoc};
use crate::proxy::domains::DomainList;

use super::boot::Boot;
use super::network::Net;

/// Starts the task that keeps the `site/<name>/` entries equal to the table of own sites.
pub(super) fn spawn_site_announce(boot: &mut Boot, net: &Net, domain_list: &DomainList) {
    let doc = SitesDoc::new(domain_list.shared_replica());
    let task = crate::node::output::spawn(run_site_announce(doc, net.sites.clone()));
    boot.background_abort_handles.push(task.abort_handle());
}
