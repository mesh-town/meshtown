//! Sites of this node shared with the network members: a name and TCP ports in `site/<name>/` entries of the
//! shared document. The host looks the name up itself; the guest never sees an address.
//!
//! What it does: the site vocabulary (types, the name rules, entry key and value, the table of our own sites,
//! reading and writing the document, the announcer).
//! What it does not do: it does not accept connections and does not open a site for a guest; `mod.rs` has no logic.
//! Links: the document — `crate::ports_sharing::store` (ports) and the same replica; the name rules —
//! `crate::exit::internal_net`.
//!
//! Files: `types` — types and `site_name`; `record` — entry key and value; `table` — our own sites;
//! `doc` — the document; `announce` — keeps the document equal to the table.

pub mod announce;
pub mod doc;
pub mod record;
pub mod table;
pub mod types;

pub use announce::run_site_announce;
pub use doc::{SiteView, SitesDoc};
pub use record::{
    decode_site_record, encode_site_record, site_from_key, site_key, SiteRecord, SITE_PREFIX,
    SITE_RECORD_VERSION,
};
pub use table::SitesTable;
pub use types::{site_name, Site, SiteState, UsedSite, MAX_SITE_PORTS};
