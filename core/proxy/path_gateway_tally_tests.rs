use super::*;

fn at(base: Instant, secs: u64) -> Instant {
    base + Duration::from_secs(secs)
}

#[test]
fn the_first_event_is_written_at_once() {
    let mut tally = Tally::default();
    assert_eq!(
        tally.note(Instant::now()).as_deref(),
        Some("udp gateway → direct (marked)")
    );
}

#[test]
fn events_inside_the_window_are_counted_not_written() {
    let t0 = Instant::now();
    let mut tally = Tally::default();
    tally.note(t0);
    for s in 1..60 {
        assert_eq!(tally.note(at(t0, s)), None);
    }
}

#[test]
fn the_first_event_after_the_window_writes_the_total() {
    let t0 = Instant::now();
    let mut tally = Tally::default();
    tally.note(t0);
    for s in 1..60 {
        tally.note(at(t0, s));
    }
    let line = tally.note(at(t0, 61)).expect("a line");
    assert!(line.contains("60 sessions"), "{line}");
}

#[test]
fn the_window_restarts_after_a_line() {
    let t0 = Instant::now();
    let mut tally = Tally::default();
    tally.note(t0);
    assert!(tally.note(at(t0, 61)).is_some());
    assert_eq!(tally.note(at(t0, 71)), None);
    let line = tally.note(at(t0, 122)).expect("a line");
    assert!(line.contains("2 sessions"), "{line}");
}
