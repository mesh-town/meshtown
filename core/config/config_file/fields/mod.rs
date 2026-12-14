//! The settings field table: one row per path, from which lists, key sets and parsing are taken.

mod doc;
mod kinds_devices;
mod kinds_ifaces;
mod kinds_list;
mod kinds_named;
mod kinds_relay;
mod kinds_scalar;
mod kinds_sites;
mod kinds_text;
mod kinds_used_sites;
mod row;
mod select;
mod table;
mod value;

pub(crate) use doc::{debug_settings, ConfigDoc, NetDoc};
pub(crate) use kinds_scalar::tunnel_available;
#[cfg(test)]
pub(crate) use kinds_scalar::TUNNEL_SUPPORTED;
pub(crate) use row::{Block, Field, Mode};
pub(crate) use select::{
    editable_paths, field_by_path, known_keys, live_paths, read_only_paths, restart_paths, rows_of,
    section_names, section_names_of,
};
pub(crate) use table::FIELDS;
