//! Whether the withdrawal of the own revocation is enough to give the role back.

use std::collections::BTreeSet;

use crate::transport::net::{NetResult, PeerId};

use super::super::authority::Power;
use super::super::record::{tally_input, AclKind, ACL_PREFIX};
use super::super::runtime::Access;
use super::super::tally::{tally, Ledger};

/// What the list is without my revocation of a node.
pub(in super::super) struct Takeback {
    /// The withdrawal alone gives the role back and changes nothing else.
    pub(in super::super) alone: bool,
    /// The earliest time of a new grant in that list: a record that counts only there must not be
    /// later than the grant.
    pub(in super::super) floor: u64,
}

/// The members and the admins without `p`.
fn others(l: &Ledger, p: PeerId) -> (BTreeSet<PeerId>, BTreeSet<PeerId>) {
    let mut members = l.admitted.clone();
    members.retain(|s| l.is_member(s) && *s != p);
    let mut admins = l.admins.clone();
    admins.remove(&p);
    (members, admins)
}

/// Reads the records once and writes nothing.
pub(in super::super) async fn takeback(a: &Access, p: PeerId) -> NetResult<Takeback> {
    let entries = a.shared.scan(ACL_PREFIX).await?;
    let (mut input, _) = tally_input(a.root, a.me, &entries);
    let now = tally(&input);
    let all = input.powers.len();
    let me = a.me;
    input
        .powers
        .retain(|w| w.author != me || w.subject != p || w.power != Power::Revoke);
    if input.powers.len() == all {
        return Ok(Takeback {
            alone: false,
            floor: 0,
        });
    }
    let without = tally(&input);
    let same = others(&now, p) == others(&without, p);
    let alone = without.is_admin(&p) && same;
    let floor = without.standing.floor(me, AclKind::Grant, p);
    Ok(Takeback { alone, floor })
}
