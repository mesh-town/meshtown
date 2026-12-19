//! Tests of the repeat of a spent invite on the owner path, beyond the plain repeat: an invite that was never
//! issued, and a mark that appears while the request waits out the claim settle time.
//!
//! The fixtures are those of `server_owner_frame_tests`: a real `InviteServer` over a filled in-memory list.

use std::time::Duration;

use tokio::time::sleep;

use super::*;

#[tokio::test]
async fn a_member_with_an_unknown_invite_is_unknown() {
    // given: the owner is a member: an admin let it in by the issued invite
    let node = setup_node(admin_view()).await;
    assert_key(node.when_owner_asks(&secret(7)).await);
    // when: the same owner brings the secret of an invite nobody issued
    let session = node.fx.when_client_connects().await;
    let other = InviteSecret::from_bytes([8; 32]);
    let reply = session
        .when_asks(&owner_frame(&secret(7), &other, pid(1)))
        .await;
    // then: the verdict stays "unknown", and there is no key
    assert_refused(reply, RedeemCode::Unknown);
}

#[tokio::test]
async fn a_mark_during_the_settle_wait_gives_the_same_owner_the_key() {
    // given: a request that waits out the claim settle time
    let node = setup_node(admin_view()).await;
    let owner = secret(7);
    let ask = node.when_owner_asks(&owner);
    // when: meanwhile another holder burns the invite and admits the same owner
    let meanwhile = async {
        sleep(Duration::from_millis(500)).await;
        node.when_marked_used().await;
        node.when_admit_key_holds(server_id(), pid(7), AclKind::Admit, pid(7));
    };
    let (reply, ()) = tokio::join!(ask, meanwhile);
    // then: the owner gets the key
    assert_key(reply);
}
