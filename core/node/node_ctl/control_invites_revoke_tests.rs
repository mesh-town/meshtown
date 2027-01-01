//! Tests of the revocation through `NodeCtl`, on the rig of the parent tests.

use super::*;
use crate::invite::store::USED_PREFIX;
use crate::transport::net::Replica;

async fn revoke(rig: &Rig, hash: &str) -> Result<InvitesReply, MemberError> {
    list_for(
        &rig.store,
        &rig.members,
        Some(rig.verdicts()),
        (Some(Edit::Revoke(hash.to_string())), rig.kept.as_deref()),
    )
    .await
}

async fn marked(rig: &Rig, hash: &str) -> bool {
    let key = format!("{USED_PREFIX}{hash}").into_bytes();
    let found = rig.replica.scan(&key).await.unwrap();
    !found.is_empty()
}

#[tokio::test]
async fn admin_revokes_and_the_kept_string_is_dropped() {
    // given: two kept invites of ours
    let rig = setup(true).await;
    let other = "ab".repeat(32);
    rig.given_issue(rig.me, H1, None);
    rig.given_issue(rig.me, &other, None);
    rig.given_kept(H1);
    rig.given_kept(&other);
    // when
    let reply = revoke(&rig, H1).await.unwrap();
    // then
    assert_eq!(reply.invites.len(), 1);
    assert_eq!(reply.invites[0].hash, other);
    let path = rig.kept.as_deref().unwrap();
    assert_eq!(kept_hashes(path), BTreeSet::from([other]));
    assert!(marked(&rig, H1).await);
}

#[tokio::test]
async fn non_admin_is_refused_and_no_mark_is_written() {
    // given
    let rig = setup(false).await;
    rig.given_issue(pid(3), H1, None);
    // when
    let err = revoke(&rig, H1).await.unwrap_err();
    // then
    let refused = matches!(
        err,
        MemberError::Refused {
            code: "not_admin",
            ..
        }
    );
    assert!(refused, "{err:?}");
    assert!(!marked(&rig, H1).await);
}

#[tokio::test]
async fn unknown_hash_is_not_found() {
    // given
    let rig = setup(true).await;
    // when
    let err = revoke(&rig, H1).await.unwrap_err();
    // then
    assert!(
        matches!(&err, MemberError::Action(ActionError::NotFound(_))),
        "{err:?}"
    );
    assert!(!marked(&rig, H1).await);
}
