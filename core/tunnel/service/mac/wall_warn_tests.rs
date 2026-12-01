use std::time::{Duration, Instant};

use super::Warn;

#[test]
fn first_warning_passes() {
    assert!(Warn::new().pass("a", Instant::now()));
}

#[test]
fn same_text_waits_a_minute() {
    let (mut warn, t0) = (Warn::new(), Instant::now());
    assert!(warn.pass("a", t0));
    assert!(!warn.pass("a", t0 + Duration::from_secs(2)));
    assert!(!warn.pass("a", t0 + Duration::from_secs(59)));
    assert!(warn.pass("a", t0 + Duration::from_secs(60)));
    assert!(!warn.pass("a", t0 + Duration::from_secs(61)));
}

#[test]
fn new_text_passes_at_once() {
    let (mut warn, t0) = (Warn::new(), Instant::now());
    assert!(warn.pass("a", t0));
    assert!(warn.pass("b", t0 + Duration::from_secs(2)));
}

#[test]
fn success_resets_the_gate() {
    let (mut warn, t0) = (Warn::new(), Instant::now());
    assert!(warn.pass("a", t0));
    warn.reset();
    assert!(warn.pass("a", t0 + Duration::from_secs(2)));
}
