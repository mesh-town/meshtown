//! Announcer of our own sites: keeps the entries `site/<name>/` of the shared document equal to the table.
//!
//! What it does: at the first cycle removes our own entries that are not in the table; on each change of the
//! table, and every 30 s, writes the difference from the last written state. A failed write does not stop the
//! removals of the same cycle; the next cycle retries.
//! What it does not do: it never touches the entries of other nodes, and it does not accept connections.
//! Links: `SitesTable` (the list, the signal), `SitesDoc` (the document).

use std::collections::HashMap;
use std::time::Duration;

use anyhow::Result;
use tokio::time::timeout;

use crate::node::output::say;

use super::doc::SitesDoc;
use super::record::SiteRecord;
use super::table::SitesTable;
use super::types::Site;

/// Retry after a document error and the ceiling of waiting for the signal.
const RETRY_AFTER: Duration = Duration::from_secs(30);

type Announced = HashMap<String, SiteRecord>;

/// What to write and what to remove: the difference between the list and the last written one.
pub(crate) fn diff_sites(sites: &[Site], announced: &Announced) -> (Vec<Site>, Vec<String>) {
    let write = sites
        .iter()
        .filter(|s| announced.get(&s.name) != Some(&SiteRecord::from(*s)))
        .cloned()
        .collect();
    let mut remove: Vec<String> = announced
        .keys()
        .filter(|name| sites.iter().all(|s| &s.name != *name))
        .cloned()
        .collect();
    remove.sort_unstable();
    (write, remove)
}

/// The announcer's endless loop.
pub async fn run_site_announce(store: SitesDoc, table: SitesTable) {
    let changed = table.changed_signal();
    let mut announced = Announced::new();
    let mut has_cleaned_stale = false;
    loop {
        if let Err(e) = cycle(&store, &table, &mut announced, &mut has_cleaned_stale).await {
            say("port", format!("sites not written: {e:#}"));
        }
        let _ = timeout(RETRY_AFTER, changed.notified()).await;
    }
}

/// One cycle: the first removal of stale entries, the writes, the removals. The first error is returned
/// after all steps ran.
pub(crate) async fn cycle(
    store: &SitesDoc,
    table: &SitesTable,
    announced: &mut Announced,
    has_cleaned_stale: &mut bool,
) -> Result<()> {
    let sites: Vec<Site> = table
        .sites_with_state()
        .into_iter()
        .map(|(s, _)| s)
        .collect();
    let stale = remove_unlisted_once(store, &sites, has_cleaned_stale).await;
    let (write, remove) = diff_sites(&sites, announced);
    let written = publish_changed(store, write, announced).await;
    let removed = unpublish_dropped(store, remove, announced).await;
    stale.and(written).and(removed)
}

/// Removes our own entries that are not in the list, on the first successful call only.
async fn remove_unlisted_once(
    store: &SitesDoc,
    sites: &[Site],
    has_cleaned_stale: &mut bool,
) -> Result<()> {
    if *has_cleaned_stale {
        return Ok(());
    }
    for name in store.own_names().await? {
        if sites.iter().all(|s| s.name != name) {
            store.unpublish(&name).await?;
        }
    }
    *has_cleaned_stale = true;
    Ok(())
}

/// Writes every changed entry; a failure of one does not stop the others.
async fn publish_changed(
    store: &SitesDoc,
    write: Vec<Site>,
    announced: &mut Announced,
) -> Result<()> {
    let mut first_error = Ok(());
    for site in write {
        match store.publish(&site).await {
            Ok(()) => {
                announced.insert(site.name.clone(), SiteRecord::from(&site));
            }
            Err(e) => first_error = first_error.and(Err(e)),
        }
    }
    first_error
}

/// Removes the entries that left the table; a failure of one does not stop the others.
async fn unpublish_dropped(
    store: &SitesDoc,
    remove: Vec<String>,
    announced: &mut Announced,
) -> Result<()> {
    let mut first_error = Ok(());
    for name in remove {
        match store.unpublish(&name).await {
            Ok(()) => {
                announced.remove(&name);
            }
            Err(e) => first_error = first_error.and(Err(e)),
        }
    }
    first_error
}

#[cfg(test)]
#[path = "announce_tests.rs"]
mod tests;
