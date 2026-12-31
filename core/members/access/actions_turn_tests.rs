//! Tests of the turn of the actions: two actions of this node never work on the same list at once.

use super::freeze_tests::{frozen, spied};
use super::support::*;
use crate::members::access::actions::MemberAction;
use crate::members::access::write_spy::Write;
use crate::transport::net::contract::pid;

#[tokio::test]
async fn two_removals_at_once_keep_both_freezes() {
    // given: two administrators, and a slow write of the revocation
    let mut world = setup(Seat::Root);
    let (a, b) = (other_admin(), pid(5));
    world.given_administrator(a);
    world.given_administrator(b);
    let spy = spied(&mut world);
    spy.delay(b"acl/unadmin/");
    // when
    let both = tokio::join!(
        world.apply(MemberAction::Revoke(a)),
        world.apply(MemberAction::Revoke(b)),
    );
    // then
    assert_eq!(both, (Ok(true), Ok(true)));
    assert_eq!(frozen(&world, a).subject, a);
    assert_eq!(frozen(&world, b).subject, b);
    // no action withdrew the freeze that the other one had not put in force yet
    assert!(!spy.writes().iter().any(|w| w.0 == Write::Del));
}
