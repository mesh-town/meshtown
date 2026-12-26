//! The settings field table: one row per path, from which lists, key sets and parsing are taken.
//!
//! - `table` — the `FIELDS` table: all rows, in the output order of the file
//! - `row` — one table row: path, page mode, secret flag and value kind
//! - `value` — the value kind: how to read a value and what to say on a miss
//! - `select` — selections from the table, in table order
//! - `doc` — table-driven output: the `config` section and the settings `Debug`
//! - `kinds_*` — the value kinds: `kinds_scalar`, `kinds_named`, `kinds_text`, `kinds_list`, `kinds_ifaces`,
//!   `kinds_relay`, `kinds_devices`, `kinds_sites`, `kinds_used_sites` and `kinds_log`.

mod doc;
mod kinds_devices;
mod kinds_ifaces;
mod kinds_list;
mod kinds_log;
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
