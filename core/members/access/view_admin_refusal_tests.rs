//! Tests of the verdict view (`view.rs`), part four: the refusal of an admin that calls this node excluded,
//! the cap of the refusal log and the news that drop such a refusal. Child module of `view_tests.rs`: `cast`,
//! `verdicts`, `ledger` and the other helpers are there.

use super::*;

/// `a` is an admin, `b` and `c` are members, `d` is excluded, `x` is unknown, `m` is this node.
fn network() -> Ledger {
    let Cast { m, a, b, c, d, .. } = cast();
    let mut l = ledger(&[m, a, b, c], &[d]);
    l.admins.insert(a);
    l
}

type Noted = (PeerId, Side, Deny);

fn refused_by(refusals: &[Noted]) -> AccessView {
    let view = view_of(verdicts(cast().m, network()));
    for (peer, side, deny) in refusals {
        view.note_refusal(*peer, *side, *deny);
    }
    view
}

#[test]
fn only_an_admin_refusing_me_as_excluded_counts() {
    let Cast { a, b, c, d, x, .. } = cast();
    let (them, out) = (Side::Them, Deny::Excluded);
    let cases: [(&str, &[Noted], bool); 9] = [
        ("an admin", &[(a, them, out)], true),
        ("a member", &[(b, them, out)], false),
        ("two members", &[(b, them, out), (c, them, out)], false),
        ("an excluded node", &[(d, them, out)], false),
        ("an unknown node", &[(x, them, out)], false),
        ("refused", &[(a, them, Deny::Refused)], false),
        ("unlisted", &[(a, them, Deny::Unlisted)], false),
        ("left", &[(a, them, Deny::Left)], false),
        ("my own refusal", &[(a, Side::Me, out)], false),
    ];
    for (name, refusals, counts) in cases {
        let view = refused_by(refusals);
        assert_eq!(view.excluded_by_admin(), counts, "{name}");
    }
    let unpublished = AccessView::pending();
    unpublished.note_refusal(a, them, out);
    assert!(!unpublished.excluded_by_admin(), "no list yet");
}

#[test]
fn strangers_do_not_push_out_the_refusal_of_an_admin() {
    // given: an admin turned this node away
    let admin = cast().a;
    let view = refused_by(&[(admin, Side::Them, Deny::Excluded)]);
    // when: many strangers dial in after it
    for seed in 100..200 {
        view.note_refusal(pid(seed), Side::Me, Deny::Unlisted);
    }
    // then: the log is full and the admin's refusal is still in it
    assert_eq!(view.refusals().len(), 64);
    assert!(view.excluded_by_admin());
}

#[test]
fn the_oldest_refusal_of_others_goes_when_none_is_mine() {
    let view = AccessView::open();
    for seed in 1..=65 {
        view.note_refusal(pid(seed), Side::Them, Deny::Excluded);
    }
    let kept: BTreeSet<PeerId> = view.refusals().into_iter().map(|(p, _)| p).collect();
    assert_eq!(kept.len(), 64);
    assert!(!kept.contains(&pid(1)), "the oldest one must go");
    assert!(kept.contains(&pid(65)), "the newest one must stay");
}

/// The list of `network` with the time of the record about this node; `out` — the record excludes it.
fn news(at: Option<u64>, out: bool) -> Verdicts {
    let m = cast().m;
    let mut l = network();
    l.standing.latest.extend(at.map(|t| (m, t)));
    l.excluded
        .extend(out.then(|| (m, Exclusion::removed(cast().a, 10))));
    verdicts(m, l)
}

/// A view with the list `first`, two refusals by others and then the list `second`.
fn after_news(first: Option<Verdicts>, second: Verdicts) -> Vec<(PeerId, Deny)> {
    let view = AccessView::open();
    first.map(|v| view.publish(v));
    view.note_refusal(cast().a, Side::Them, Deny::Excluded);
    view.note_refusal(cast().b, Side::Them, Deny::Refused);
    view.publish(second);
    let kept = view.refusals().into_iter();
    kept.map(|(p, r)| (p, r.deny)).collect()
}

#[test]
fn a_newer_record_about_me_drops_the_refusal() {
    let Cast { b, .. } = cast();
    for before in [Some(5), None] {
        let kept = after_news(Some(news(before, false)), news(Some(9), false));
        assert_eq!(kept, [(b, Deny::Refused)], "before: {before:?}");
    }
}

#[test]
fn the_refusal_stays_without_a_newer_record_that_lets_me_in() {
    let Cast { a, b, .. } = cast();
    let both = [(a, Deny::Excluded), (b, Deny::Refused)];
    let cases = [
        (
            "the same time",
            Some(news(Some(5), false)),
            news(Some(5), false),
        ),
        (
            "an earlier time",
            Some(news(Some(5), false)),
            news(Some(4), false),
        ),
        ("no time now", Some(news(Some(5), false)), news(None, false)),
        (
            "newer but excluded",
            Some(news(Some(5), false)),
            news(Some(9), true),
        ),
        ("the first list", None, news(Some(9), false)),
    ];
    for (name, first, second) in cases {
        assert_eq!(after_news(first, second), both, "{name}");
    }
}
