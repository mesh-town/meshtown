//! Network invite string: building it by the console command `invite` and parsing the `--invite` flag.
//!
//! What it does: builds a `mesh-invite2-…` string (one-time secret, network marker, label, build
//! time, up to five member addresses) and parses it back; writing the issue record into the network
//! document is done by `Issued::commit`.
//! What it doesn't do: the string holds no network key — a member hands it over via `invite::wire` after
//! the secret is checked; storage and network are in `invite::store`, `invite::server`, `invite::redeem`.
//! Links: takes its own address from the stack (`own_addr`), knows the other members through `membership::Members` (keys only:
//! dialing goes by key); a member record is `net_mainline::record::RosterEntry`; called by `console` (the `invite` command) and
//! `cli` (the `--invite` flag).
//!
//! - `build` — builds the invite string, and the invite of a live node (`make`)
//! - `head` — the one-time secret, network mark, label and issue time
//! - `issued` — the built invite and the step that writes its issue record
//! - `issuer` — who may issue an invite: an admin that is still a member
//! - `dealt` — an issued invite and the members that saved its entry
//! - `hold_wire` — the HOLD frames: save the invite entry, and the answer
//! - `spread` — collects the online members that saved the invite entry
//! - `known` — fills bare member entries with a proven address
//! - `open` — the list of open invites and the edit of a label
//! - `parse` — parses an invite string into `ParsedInvite`
//! - `proof` — the proof that the newcomer owns its key, and the admission record
//! - `redeem_round` — the client decisions: which frame to send, what answers mean
//! - `rekey` — joins with a fresh key when the issuer refuses the old one
//! - `server_owner` — the owner path of the invite server
//! - `server_owner_admit` — the admission of the newcomer and the mark of the invite
//! - `server_slots` — the places of the invite server: taken after the check, one per newcomer node
//! - `store_admins` — the managed-network rule: whose issue records and used marks count

use serde::{Deserialize, Serialize};

use crate::transport::net::PeerAddr;
use crate::transport::net_mainline::record::RosterEntry;

mod build;
mod dealt;
mod head;
pub mod hold_wire;
mod issued;
mod issuer;
mod known;
pub mod open;
mod parse;
pub mod proof;
pub mod redeem;
mod redeem_round;
pub mod rekey;
pub mod server;
mod server_owner;
mod server_owner_admit;
mod server_slots;
mod spread;
pub mod store;
mod store_admins;
pub use store_admins::RecordAuthors;
#[cfg(test)]
pub(crate) mod test_responder;
pub mod wire;
pub(crate) use build::own_addr;
pub use build::{build_keyed, make, Source};
pub use dealt::{Dealt, Reach};
pub use head::{check_fresh, hash_hex_of, same_network, InviteHead, InviteSecret, INVITE_TTL_SECS};
pub use issued::Issued;
pub use issuer::{NotAdmin, OutOfNetwork};
pub use parse::{looks_like_invite, parse, TEXT_OLD_INVITE, TEXT_V3_INVITE};

/// Prefix of the invite string; carries the format number.
pub const INVITE_PREFIX: &str = "mesh-invite2-";
/// Prefix of the earlier invite kind (with the network key inside): recognized but not accepted.
pub const OLD_INVITE_PREFIX: &str = "mesh-invite1-";
/// How many members (counting the inviter) fit in one invite.
pub const MAX_INVITE_PEERS: usize = 5;
/// How many members the QR code of an invite carries: the issuer and the holders of the copy come first
/// in `spread::ordered`, so the first three are the ones most likely online; fewer entries keep the code small.
pub const QR_INVITE_PEERS: usize = 3;
/// How many direct addresses a record without relay holds.
pub const MAX_DIRECT_ADDRS: usize = 2;
/// The same limit when the default route is unknown: a LAN address can't be told from a bridge one,
/// so more candidates are kept.
pub const MAX_DIRECT_ADDRS_NO_ROUTE: usize = 4;
/// Limit of the invite string length in characters.
pub const MAX_INVITE_CHARS: usize = 4_000;
/// Limit of the invite size in bytes (before base32).
pub const MAX_INVITE_BYTES: usize = 2_000;

/// Format number of the invite: the body plus the network kind and creator. A member record without
/// relay and addresses is legal and means "dial by key".
const INVITE_MANAGED_VERSION: u8 = 4;

/// The `kind` byte of a Managed network in a version 4 invite.
pub const INVITE_KIND_MANAGED: u8 = 1;

/// Internal form of the invite before base32 — the field order is the format, it must not change.
#[derive(Serialize, Deserialize)]
struct Invite {
    version: u8,
    network_id: [u8; 4],
    label: Option<String>,
    secret: [u8; 32],
    made_unix: u64,
    peers: Vec<RosterEntry>,
}

/// Internal form of a version 4 invite: the body (its `version` is 4), then the network kind
/// and the 32 bytes of the network creator.
#[derive(Serialize, Deserialize)]
struct InviteV4 {
    body: Invite,
    kind: u8,
    root: [u8; 32],
}

/// A parsed invite.
#[derive(Clone, Debug)]
pub struct ParsedInvite {
    pub head: InviteHead,
    pub peers: Vec<PeerAddr>,
    pub warnings: Vec<String>,
}
