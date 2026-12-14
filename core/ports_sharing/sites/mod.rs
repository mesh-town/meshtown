//! Sites of this node shared with the network members: a name and TCP ports in `site/<name>/` entries of the
//! shared document. The host looks the name up itself; the guest never sees an address.
//!
//! What it does: the site vocabulary (types, the name rules, entry key and value, the table of our own sites,
//! reading and writing the document, the announcer, serving a request).
//! What it does not do: it does not read the request frame; `mod.rs` has no logic.
//! Links: the document — `crate::ports_sharing::store` (ports) and the same replica; the name rules —
//! `crate::exit::internal_net`.
//!
//! Files: `types` — types and `site_name`; `record` — entry key and value; `table` — our own sites;
//! `doc` — the document; `gate` — places for lookups; `announce` — keeps the document equal to the table; `reach` — name lookup and connection;
//! `serve` — a guest's request; `check` — the host's own check of its rows.

pub mod announce;
pub(crate) mod check;
pub mod doc;
pub(crate) mod gate;
pub mod reach;
pub mod record;
pub(crate) mod serve;
pub mod table;
pub mod types;

pub use announce::run_site_announce;
pub(crate) use check::run_site_check;
pub use doc::{SiteView, SitesDoc};
pub(crate) use reach::SiteIo;
pub use record::{
    decode_site_record, encode_site_record, site_from_key, site_key, SiteRecord, SITE_PREFIX,
    SITE_RECORD_VERSION,
};
pub(crate) use serve::serve_site;
pub use table::SitesTable;
pub use types::{site_name, Site, SiteState, UsedSite, MAX_SITE_PORTS};

#[cfg(test)]
mod serve_busy_tests;
#[cfg(test)]
mod serve_cut_tests;
#[cfg(test)]
mod serve_normal_tests;
#[cfg(test)]
pub(crate) mod serve_support;
#[cfg(test)]
mod serve_tests;
