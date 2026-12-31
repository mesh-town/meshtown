//! The server does not admit a second node by an invite that a former admin marked used.

use bytes::Bytes;

use super::support::*;
use super::*;
use crate::invite::store::{used_key, UsedRecord};
use crate::members::access::authority::{Power, PowerIn};
use crate::members::access::tally::tally;
use crate::transport::net::facade::test_support::{pid, secret};
use crate::transport::net::ReplicaEntry;

#[tokio::test]
async fn invite_marked_by_a_demoted_admin_admits_no_second_node() {
    // given: `pid(3)` was an admin, marked the invite used and lost the role
    let other = pid(3);
    let mut input = input_of(&[other]);
    let steps = [
        (Power::Grant, 2_000_000),
        (Power::Revoke, (now() + 1) * 1_000_000),
    ];
    input.powers.extend(steps.map(|(power, ts_micros)| PowerIn {
        author: me(),
        power,
        subject: other,
        ts_micros,
    }));
    let ledger = tally(&input);
    assert!(!ledger.admins.contains(&other));
    let node = setup_managed_node(access_with(ledger)).await;
    node.when_issued_by(me(), now() - 50, "Masha");
    let used = UsedRecord {
        v: 1,
        used_unix: now() - 10,
    };
    node.mem.put_raw(ReplicaEntry {
        author: other,
        key: used_key(&issued().hash_hex()),
        value: Bytes::from(postcard::to_stdvec(&used).unwrap()),
        ts_micros: (now() - 10) * 1_000_000,
    });
    // when
    let reply = node.when_owner_asks(&secret(7)).await;
    // then
    assert_refused(reply, RedeemCode::Used);
    assert_eq!(node.count("acl/admit/").await, 0);
}
