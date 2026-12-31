//! Scenes in which the removal of a former admin voided the records of other nodes, or in which a
//! copy of a removal meets an own record under the same key.

use super::support::*;
use crate::members::access::actions::MemberAction;
use crate::members::access::record::AclKind;
use crate::transport::net::contract::pid;
use crate::transport::net::PeerId;

pub(super) fn second_admin() -> PeerId {
    pid(5)
}

pub(super) fn third_admin() -> PeerId {
    pid(6)
}

pub(super) fn q() -> PeerId {
    pid(7)
}

pub(super) fn x() -> PeerId {
    pid(8)
}

/// The creator `me` and its network without any record.
pub(super) fn empty_world() -> World {
    build(crate::transport::net::contract::secret(1).peer_id())
}

pub(super) async fn remove_and_return(world: &World) {
    for act in [
        MemberAction::Exclude(other_admin(), None),
        MemberAction::Admit(other_admin()),
    ] {
        assert_eq!(world.apply(act).await, Ok(true));
    }
}

/// A gave Q the role and admitted X; P removed A; B admitted A again.
fn readmitted_admin(role_back: bool) -> World {
    let world = empty_world();
    let (p, b, a) = (other_admin(), second_admin(), third_admin());
    for node in [b, p, a, q()] {
        world.given_admit(1, world.me, node);
    }
    for node in [b, p, a] {
        world.given_grant(2, world.me, node);
    }
    world.given_grant(3, a, q());
    world.given_admit(4, a, x());
    world.given_exclude(5, p, a);
    world.given_admit(6, b, a);
    if role_back {
        world.given_grant(7, b, a);
    }
    world
}

#[tokio::test]
async fn a_return_keeps_out_what_a_removal_of_a_readmitted_admin_voided() {
    for role_back in [false, true] {
        let world = readmitted_admin(role_back);
        let a = third_admin();
        remove_and_return(&world).await;
        let ledger = world.ledger();
        assert!(!ledger.is_admin(&q()), "role back: {role_back}");
        assert!(!ledger.is_member(&x()), "role back: {role_back}");
        assert!(ledger.is_member(&a));
        assert_eq!(ledger.is_admin(&a), role_back);
    }
}

/// Another admin takes the role from P, so the records of P stay in force, and `me` gives it back.
pub(super) async fn take_and_return_the_role(world: &World, at: u64) {
    world.given_record(at, second_admin(), AclKind::Revoke, other_admin());
    let act = MemberAction::Grant(other_admin());
    assert_eq!(world.apply(act).await, Ok(true));
}

/// `me` excluded X and took the role of Q. Q admitted X after that, got the role back from B, and
/// lost it to P.
pub(super) fn own_revocation_under_the_copy() -> World {
    let world = empty_world();
    let (p, b) = (other_admin(), second_admin());
    for node in [b, p, q(), x()] {
        world.given_admit(1, world.me, node);
    }
    for node in [b, p, q()] {
        world.given_grant(2, world.me, node);
    }
    world.given_exclude(3, world.me, x());
    world.given_record(10, world.me, AclKind::Revoke, q());
    world.given_admit(11, q(), x());
    world.given_grant(12, b, q());
    world.given_record(15, p, AclKind::Revoke, q());
    world
}

#[tokio::test]
async fn a_copy_over_an_own_revocation_brings_nobody_back() {
    let world = own_revocation_under_the_copy();
    take_and_return_the_role(&world, 20).await;
    let ledger = world.ledger();
    assert!(!ledger.is_member(&x()));
    assert!(!ledger.is_admin(&q()));
    assert!(ledger.is_admin(&other_admin()));
}
