//! The host checks its own sites: each new row gets a state, found the same way a guest's request finds it.
//!
//! What it does: for each row with an unknown state, one lookup and one connection to the first port, then
//! the state of the row. It runs again after every replacement of the list.
//! What it does not do: it does not hold a lock across the lookup, and a late result does not mark a new
//! row (`SitesTable::set_state` matches the name and the first port).

use super::reach::{reach_site, SiteIo};
use super::table::SitesTable;
use super::types::SiteState;

/// Checks the rows until the table is gone.
pub(crate) async fn run_site_check(sites: SitesTable, io: SiteIo) {
    let mut replaced = sites.subscribe();
    loop {
        check_unknown_rows(&sites, &io).await;
        if replaced.changed().await.is_err() {
            return;
        }
    }
}

async fn check_unknown_rows(sites: &SitesTable, io: &SiteIo) {
    for (site, state) in sites.sites_with_state() {
        let Some(&first) = site.ports.first() else {
            continue;
        };
        if state == SiteState::Unknown {
            let found = reach_site(io, &site.name, first).await;
            sites.set_state(
                &site.name,
                first,
                found.map_or_else(|s| s, |_| SiteState::Ok),
            );
        }
    }
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
