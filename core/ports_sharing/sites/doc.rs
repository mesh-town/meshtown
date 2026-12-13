//! Reading and writing site entries in the shared document: `publish`/`unpublish`/`own_names` for the
//! announcer, `read_all` for readers. The read deadline is set by the caller.

use std::sync::Arc;

use anyhow::Result;

use crate::transport::net::{live, NetError, PeerId, Replica, ReplicaEntry};

use super::record::{
    decode_site_record, encode_site_record, site_from_key, site_key, SiteRecord, SITE_PREFIX,
};
use super::types::Site;

/// The sites in the document over a replica (our own author is `r.me()`).
#[derive(Clone)]
pub struct SitesDoc {
    r: Arc<dyn Replica>,
}

/// A site entry of one node; `record: None` — the value is corrupt, has an unknown version or is over a limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteView {
    pub author: PeerId,
    pub name: String,
    pub record: Option<SiteRecord>,
}

impl SitesDoc {
    pub fn new(r: Arc<dyn Replica>) -> SitesDoc {
        SitesDoc { r }
    }

    /// Writes the entry under `site/<name>/`.
    pub async fn publish(&self, site: &Site) -> Result<()> {
        let value = encode_site_record(&SiteRecord::from(site));
        self.r
            .set_own(&site_key(&site.name), value.into())
            .await
            .map_err(NetError::into_anyhow)?;
        Ok(())
    }

    /// Removes the entry by the exact key with a slash; if there was no entry, a harmless tombstone.
    pub async fn unpublish(&self, name: &str) -> Result<()> {
        self.r
            .del_own(&site_key(name))
            .await
            .map_err(NetError::into_anyhow)?;
        Ok(())
    }

    /// The names of our own live entries (not tombstones), ascending; the value is not read.
    pub async fn own_names(&self) -> Result<Vec<String>> {
        let me = self.r.me();
        let mut names: Vec<String> = self
            .scan_sites()
            .await?
            .iter()
            .filter(|e| e.author == me)
            .filter_map(|e| site_from_key(&e.key))
            .collect();
        names.sort_unstable();
        names.dedup();
        Ok(names)
    }

    /// The entries of all nodes (ours included) by author bytes, then name.
    pub async fn read_all(&self) -> Result<Vec<SiteView>> {
        let mut out: Vec<SiteView> = self
            .scan_sites()
            .await?
            .iter()
            .filter_map(view_of)
            .collect();
        out.sort_by(|a, b| (a.author.as_bytes(), &a.name).cmp(&(b.author.as_bytes(), &b.name)));
        Ok(out)
    }

    async fn scan_sites(&self) -> Result<Vec<ReplicaEntry>> {
        let entries = self
            .r
            .scan(SITE_PREFIX.as_bytes())
            .await
            .map_err(NetError::into_anyhow)?;
        Ok(live(entries))
    }
}

fn view_of(entry: &ReplicaEntry) -> Option<SiteView> {
    Some(SiteView {
        author: entry.author,
        name: site_from_key(&entry.key)?,
        record: decode_site_record(&entry.value),
    })
}
