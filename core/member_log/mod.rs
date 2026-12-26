//! The log of this device for other members (`meshtown/log/1`).
//!
//! What it does: gives the support report to the members that the owner chose.
//! What it does not do: it does not ask other devices for their log, and it does not build the report.
//! Links: the report comes from the page (`web_gui`), the check of a member from `Members`.
//! Files: `access` - the chosen members, `frame` - the bytes of request and reply,
//! `server` - the service, `source` - where the report comes from.

pub(crate) mod access;
pub(crate) mod frame;
pub(crate) mod server;
pub(crate) mod source;
