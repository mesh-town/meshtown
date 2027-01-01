//! Listener for the node page: an embedded HTTP server (the bind address depends on the `web.access` mode) that serves the page
//! for controlling the node and its API. The stack is HTTP/1.1 on axum 0.8 + tower-http.
//! The contract is described in
//! `docs/WEB-API.md`; the listener sees the node only through the `NodeControl` trait.
//!
//! Module files: `options.rs` — settings and handles (`WebOptions`, `WebHandle`, `WebShared`);
//! `host_control.rs` — `HostControl` (the slots the page addresses) and `single_slot_host`; `control.rs` — the `NodeControl` trait and errors (`ActionError`, `WebStartError`); `snapshot.rs` —
//! `NodeSnapshot` and nested structs; `listener/` — `start_web_page`, `accept_loop`, `shutdown`, the set of listening sockets;
//! `routes/` — routes and handlers; `config_api/` — config state and API; `guard.rs` —
//! request checks; `http.rs` — connection-serving server wrapper; `latest_release.rs` — the latest GitHub release for the tray; `ring.rs` — log ring;
//! `token.rs` — page token; `cookie.rs` — session cookie; `access_mark.rs` — the mark of the owner's page-access choice; `auth/` — sign-in: password hash and file,
//! temporary tokens and sessions, attempt limiter, address admission, sign-in state (no `App`).
//!
//! - `host_name` — parses the `Host` value `<label>.meshtown[:<port>]`
//! - `invite_qr` — the QR code of an invite string, as SVG
//! - `members` — the member-list API: DTOs and handlers
//! - `net_brief` — `NetBrief`: the short form of one network slot
//! - `net_name` — the display name of a network
//! - `page_proof` — the proof that the program on the page port knows the page token
//! - `probe` — a small HTTP/1.0 client for the node page on loopback
//! - `snapshot_exit` — the snapshot structs of the exit state and the routing decision
//! - `snapshot_load` — the snapshot structs of the exit-overload fields
//! - `used_elsewhere` — the site names that other networks of this node use

// A ready-made axum response (`Response`, >=128 bytes) as `Err` is the usual handler idiom: the error
// goes straight to the client, and a `Box` would add a memory allocation on every refusal for no gain.
#![allow(clippy::result_large_err, clippy::large_enum_variant)]

pub(crate) mod access_mark;
pub(crate) mod auth;
mod config_api;
mod control;
mod cookie;
mod guard;
mod host_control;
mod host_name;
mod http;
mod invite_qr;
pub(crate) mod latest_release;
mod listener;
pub(crate) mod members;
mod net_brief;
pub mod net_name;
mod options;
pub(crate) mod page_proof;
pub(crate) mod probe;
mod ring;
mod routes;
mod snapshot;
mod snapshot_exit;
mod snapshot_load;
#[cfg(test)]
pub(crate) mod test_host;
#[cfg(test)]
mod test_node;
mod token;
mod used_elsewhere;

#[doc(hidden)]
pub use auth::iface_os::set_demo_ifaces;
pub use auth::password_file::{remove_password_file, take_password_file, PASSWORD_FILE_NAME};
pub(crate) use config_api::save_key_of;
#[doc(hidden)]
pub use config_api::{ConfigState, NetRoles};
pub use control::{
    ActionError, InviteJoinState, InviteJoinView, InviteTextFuture, InvitesFuture, MemberActionReq,
    MemberError, MemberFuture, MemberLogFuture, NodeControl, OwnName, PendingInvite, SaveKey,
    WebStartError,
};
pub use host_control::{
    single_slot_host, single_slot_host_with_front, AddedSlot, HostControl, HostError, Notice,
    OpenedLocal, SlotHandle,
};
pub use listener::start_web_page;
pub use members::dto::{AdmissionInfo, Counts, ExcludedInfo, MemberRow, MembersReply, RefusalInfo};
pub use members::invites_dto::{InviteRow, InviteText, InvitesReply};
pub use options::{WebHandle, WebOptions, WebShared, DEFAULT_DRAIN, TOKEN_FILE_NAME};
pub use ring::LogRing;
#[cfg(feature = "ui-from-disk")]
pub use routes::set_ui_dir;
pub use snapshot::*;
pub use used_elsewhere::UsedElsewhere;

use std::path::PathBuf;
use std::sync::Arc;

pub(crate) struct App {
    pub shared: Arc<WebShared>,
    pub host: Arc<dyn HostControl>,
    pub token_dir: Option<PathBuf>,
    pub stopping: std::sync::atomic::AtomicBool,
    /// Network id (hex) of an invite already sent -> the slot that waits for it.
    pub pending_invites:
        std::sync::Mutex<std::collections::HashMap<String, crate::config::config_file::NetSlotId>>,
}

pub(crate) use crate::clock::unix_secs as now_unix;
