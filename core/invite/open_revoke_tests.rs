//! Tests of the revocation of an open invite (`Ledger::revoke`), on the ledger of the parent tests.

use super::*;
use crate::invite::store::used_key;

/// The admin view of `rig` after `pid` lost the role just after `since_unix`.
fn demoted(rig: &Rig, peer: PeerId, since_unix: u64) -> RecordAuthors {
    let mut authors = rig.admins.clone();
    authors.admins.remove(&peer);
    authors.former.insert(peer, since_unix * 1_000_000);
    authors
}

async fn marks(rig: &Rig, hash: &str) -> usize {
    rig.ledger.exact(used_key(hash)).await.unwrap().len()
}

#[tokio::test]
async fn revoked_invite_leaves_the_open_list() {
    // given
    let rig = setup().await;
    rig.given_own(H1, NOW - 10, Some("Anna"));
    rig.given_own(H2, NOW - 20, None);
    // when
    let got = rig.ledger.revoke(H1, NOW, rig.admins()).await;
    // then
    assert_eq!(got.unwrap(), Revoke::Done);
    let open = rig.ledger.open(NOW, rig.admins()).await.unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].hash, H2);
}

#[tokio::test]
async fn an_admin_revokes_the_invite_of_another_admin() {
    // given
    let rig = setup().await;
    rig.given(issue_by(pid(3), H1, NOW - 10, None, Some(pid(3))));
    // when
    let got = rig.ledger.revoke(H1, NOW, rig.admins()).await;
    // then
    assert_eq!(got.unwrap(), Revoke::Done);
    assert!(rig.ledger.open(NOW, rig.admins()).await.unwrap().is_empty());
}

#[tokio::test]
async fn revoke_of_a_used_invite_is_not_found_and_writes_nothing() {
    // given: another admin marked it used
    let rig = setup().await;
    rig.given_own(H1, NOW - 10, None);
    rig.given(used_by(pid(3), H1));
    // when
    let got = rig.ledger.revoke(H1, NOW, rig.admins()).await;
    // then
    assert_eq!(got.unwrap(), Revoke::NotFound);
    assert_eq!(marks(&rig, H1).await, 1);
}

#[tokio::test]
async fn revoke_of_an_expired_invite_is_not_found_and_writes_nothing() {
    // given
    let rig = setup().await;
    rig.given_own(H1, NOW - INVITE_TTL_SECS, None);
    // when
    let got = rig.ledger.revoke(H1, NOW, rig.admins()).await;
    // then
    assert_eq!(got.unwrap(), Revoke::NotFound);
    assert_eq!(marks(&rig, H1).await, 0);
}

#[tokio::test]
async fn revoke_of_an_unknown_invite_is_not_found_and_writes_nothing() {
    // given
    let rig = setup().await;
    // when
    let got = rig.ledger.revoke(H1, NOW, rig.admins()).await;
    // then
    assert_eq!(got.unwrap(), Revoke::NotFound);
    assert_eq!(marks(&rig, H1).await, 0);
}

#[tokio::test]
async fn mark_of_a_revoker_who_lost_the_role_still_counts() {
    // given: we revoked the invite of another admin and then lost the role
    let rig = setup().await;
    rig.given(issue_by(pid(3), H1, NOW - 10, None, Some(pid(3))));
    rig.ledger.revoke(H1, NOW, rig.admins()).await.unwrap();
    // when
    let later = demoted(&rig, rig.me, NOW + 1_000_000_000);
    // then
    let verdict = rig.ledger.verdict(H1, NOW, Some(&later)).await;
    assert_eq!(verdict, IssueVerdict::Used);
}

#[tokio::test]
async fn relabel_after_revoke_is_not_found() {
    // given
    let rig = setup().await;
    rig.given_own(H1, NOW - 10, Some("Anna"));
    rig.ledger.revoke(H1, NOW, rig.admins()).await.unwrap();
    // when
    let got = rig.ledger.relabel(H1, Some("Ann"), NOW, rig.admins()).await;
    // then
    assert_eq!(got.unwrap(), Relabel::NotFound);
}
