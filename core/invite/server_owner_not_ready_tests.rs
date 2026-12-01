//! Test of the owner path's last phase when the access view has no published verdicts: no admin list, so
//! no admit record and no mark. The fixture is in `server_owner_support.rs`.

use super::support::*;
use super::*;
use crate::members::access::view::AccessView;

#[tokio::test]
async fn settle_without_admin_verdicts_answers_not_ready() {
    // given: a server whose access view has no verdicts, over a list with one issued invite
    let node = setup_node(AccessView::open()).await;
    // when: the last phase runs directly (the earlier checks would refuse first)
    let (code, key) = node.when_settled_directly().await;
    // then: not ready, no key, nothing written, the invite unspent
    assert_eq!((code, key.is_none()), (RedeemCode::NotReady, true));
    node.then_invite_unspent().await;
}
