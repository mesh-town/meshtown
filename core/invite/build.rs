//! Building the invite string: the record of each member, the string itself and the invite of a live node.
//!
//! What it does: `build_keyed` writes a `mesh-invite2-…` string from a head and member addresses;
//! `make` collects them from a live node and returns an `Issued` invite.
//! What it doesn't do: parsing is in `parse`, the issue record in the network document is written by
//! `Issued::commit`. Links: called by `console` (the `invite` command) and `node_ctl::invite_wait`.

use std::collections::{BTreeSet, HashSet};

use anyhow::{bail, Context, Result};
use data_encoding::BASE32_NOPAD;

use super::{
    issuer, known, spread, store, Invite, InviteHead, InviteSecret, InviteV4, Issued, OutOfNetwork,
    INVITE_KIND_MANAGED, INVITE_MANAGED_VERSION, INVITE_PREFIX, MAX_DIRECT_ADDRS,
    MAX_DIRECT_ADDRS_NO_ROUTE, MAX_INVITE_BYTES, MAX_INVITE_PEERS,
};
use crate::members::membership::Members;
use crate::members::network_key::NetworkKey;
use crate::node::output::NET_NAME;
use crate::transport::addr_order::{truncate_ranked, PrimaryIps};
use crate::transport::net::{NetStack, PeerAddr, PeerId};
use crate::transport::net_mainline;
use crate::transport::net_mainline::record::{entry_from_addr, RosterEntry};

/// Everything a live node needs to build an invite for itself (the console command `invite`).
#[derive(Clone)]
pub struct Source {
    pub stack: NetStack,
    pub members: Members,
    pub key: NetworkKey,
    /// The creator of the network the node is in.
    pub root: PeerId,
    /// The secret an invite redemption answers with: the base of the network key.
    pub reply_secret: NetworkKey,
    pub label: Option<String>,
    /// The node's domain list: provides the network's shared document and the author for issue records.
    pub domains: crate::proxy::domains::DomainList,
}

/// How many direct addresses a record keeps: more when no default route is known.
fn direct_cap(primary: &PrimaryIps) -> usize {
    if primary.v4.is_none() && primary.v6.is_none() {
        return MAX_DIRECT_ADDRS_NO_ROUTE;
    }
    MAX_DIRECT_ADDRS
}

/// With relay direct addresses are not needed, without relay — at most `MAX_DIRECT_ADDRS`
/// (`MAX_DIRECT_ADDRS_NO_ROUTE` when no default route is known);
/// first come the default-route address and public ones, the tunnel address of another VPN (100.64/10) —
/// last (`addr_order`), but it stays if there is otherwise neither a route nor a public address;
/// a record with no relay and no addresses is legal and means "dial by key".
fn record_for_addr(addr: &PeerAddr, made_unix: u64, primary: &PrimaryIps) -> RosterEntry {
    let mut entry = entry_from_addr(addr, made_unix, primary);
    if entry.relay.is_some() {
        entry.addrs.clear();
    } else {
        truncate_ranked(&mut entry.addrs, direct_cap(primary), primary);
    }
    entry
}

/// Builds an invite string: own address first, then members, repeats by node key are dropped, at most
/// `MAX_INVITE_PEERS` records; records without hints are kept, an invite of keys alone is legal —
/// `hyper` (like `mem` in tests) dials by key.
pub fn build_keyed(
    head: &InviteHead,
    me: &PeerAddr,
    others: &[PeerAddr],
    primary: &PrimaryIps,
) -> Result<String> {
    let mut seen: HashSet<[u8; 32]> = HashSet::new();
    let mut peers: Vec<RosterEntry> = Vec::new();
    for addr in std::iter::once(me).chain(others.iter()) {
        if peers.len() >= MAX_INVITE_PEERS {
            break;
        }
        let id_bytes = *addr.id.as_bytes();
        if !seen.insert(id_bytes) {
            continue;
        }
        peers.push(record_for_addr(addr, head.made_unix, primary));
    }
    let body = Invite {
        version: INVITE_MANAGED_VERSION,
        network_id: head.network_id,
        label: head.label.clone(),
        secret: *head.secret.as_bytes(),
        made_unix: head.made_unix,
        peers,
    };
    let bytes = postcard::to_allocvec(&InviteV4 {
        body,
        kind: INVITE_KIND_MANAGED,
        root: *head.root.as_bytes(),
    })
    .context("could not write postcard")?;
    if bytes.len() > MAX_INVITE_BYTES {
        bail!(
            "invite did not fit: {} bytes with a limit of {MAX_INVITE_BYTES}",
            bytes.len()
        );
    }
    Ok(format!(
        "{INVITE_PREFIX}{}",
        BASE32_NOPAD.encode(&bytes).to_ascii_lowercase()
    ))
}

/// Own address for an invite and a snapshot: the node key and the hints of all stack transports, merged in order.
pub(crate) fn own_addr(stack: &NetStack, me: PeerId) -> PeerAddr {
    let mut addr = PeerAddr::new(me);
    stack.invite_addrs().iter().for_each(|a| addr.merge(a));
    addr
}

/// Listed members the view lets in: the string's tail may name members that have no connection right now.
fn listed_members(src: &Source) -> BTreeSet<PeerId> {
    let Some(verdicts) = src.members.access().verdicts() else {
        return Default::default();
    };
    let allowed = |p: &&PeerId| verdicts.check(**p).is_ok();
    verdicts
        .ledger
        .admitted
        .iter()
        .filter(allowed)
        .copied()
        .collect()
}

/// True when this node is excluded, so it must not issue invites.
fn me_out_of_network(src: &Source) -> bool {
    let me = src.stack.me();
    let verdicts = src.members.access().verdicts();
    verdicts.is_some_and(|v| v.ledger.excluded.contains_key(&me))
}

/// Builds the invite of a live node: own address plus the listed members (keys only: dialing goes by key).
/// Does not touch the document — `Issued::commit` does that.
pub fn make(src: &Source, for_whom: Option<&str>) -> Result<Issued> {
    if src.stack.is_closed() {
        bail!("{NET_NAME} was restarted into another town — the invite command is unavailable until the process restarts");
    }
    if me_out_of_network(src) {
        return Err(OutOfNetwork.into());
    }
    let admins = issuer::issuing_admins(src)?;
    let connected: Vec<PeerId> = src.members.ids().into_iter().collect();
    let others: Vec<PeerId> = admins.into_iter().collect();
    let me_id = src.stack.me();
    let rest = spread::rest(&connected, &listed_members(src), me_id);
    let bare: Vec<PeerAddr> = rest.iter().copied().map(PeerAddr::new).collect();
    let rest_addr = known::with_known(bare, |id| src.stack.proven_addr(id));
    let head = InviteHead {
        secret: InviteSecret::generate()?,
        network_id: src.key.subkeys().network_id,
        label: src.label.clone(),
        made_unix: net_mainline::unix_now(),
        root: src.root,
    };
    let me = own_addr(&src.stack, src.stack.me());
    let primary = PrimaryIps::probe();
    let text = build_keyed(&head, &me, &rest_addr, &primary)?;
    Ok(Issued {
        text,
        ledger: store::Ledger::of(&src.domains),
        hash: head.secret.hash_hex(),
        record: store::issue_record(head.made_unix, for_whom),
        head,
        own_addr: me,
        others,
        rest,
        primary,
        stack: src.stack.clone(),
        key: src.key.clone(),
    })
}

#[cfg(test)]
#[path = "build_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "build_noroute_tests.rs"]
mod noroute_tests;

#[cfg(test)]
#[path = "build_golden_tests.rs"]
mod golden_tests;

#[cfg(test)]
#[path = "build_holders_format_tests.rs"]
mod holders_format_tests;
