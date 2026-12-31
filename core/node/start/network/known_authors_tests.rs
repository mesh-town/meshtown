//! Tests for the member list as the source of the known authors.

use super::*;
use crate::members::access::tally::{Exclusion, Ledger};
use crate::transport::net::contract::pid;

const ME: u8 = 1;
const ROOT: u8 = 2;

fn verdicts(members: &[u8]) -> Verdicts {
    let mut ledger = Ledger::empty();
    ledger.admitted.extend(members.iter().map(|n| pid(*n)));
    ledger.admitted.insert(pid(7));
    ledger
        .excluded
        .insert(pid(7), Exclusion::removed(pid(ROOT), 1));
    ledger
        .excluded
        .insert(pid(8), Exclusion::removed(pid(ROOT), 1));
    ledger.admins.insert(pid(9));
    Verdicts {
        me: pid(ME),
        ledger: Arc::new(ledger),
        blocks: BTreeSet::new(),
    }
}

#[test]
fn no_authors_before_the_first_verdicts() {
    let view = AccessView::pending();
    assert_eq!(known_authors(view, pid(ROOT))(), None);
}

#[test]
fn no_authors_while_this_node_is_not_a_member() {
    let view = AccessView::pending();
    let source = known_authors(view.clone(), pid(ROOT));
    view.publish(verdicts(&[3]));
    assert_eq!(source(), None);
}

#[test]
fn members_removed_nodes_admins_and_the_creator_are_known() {
    let view = AccessView::pending();
    let source = known_authors(view.clone(), pid(ROOT));
    view.publish(verdicts(&[ME, 3]));
    let expected: BTreeSet<PeerId> = [ME, ROOT, 3, 7, 8, 9].map(pid).into();
    assert_eq!(source().as_deref(), Some(&expected));
}
