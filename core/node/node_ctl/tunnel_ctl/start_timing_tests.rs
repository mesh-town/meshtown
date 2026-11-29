use std::time::Duration;

use super::start_timing::Phases;

#[tokio::test(start_paused = true)]
async fn line_lists_phases_in_order_with_total() {
    let mut phases = Phases::new();
    tokio::time::advance(Duration::from_millis(10)).await;
    phases.mark("a");
    tokio::time::advance(Duration::from_millis(250)).await;
    phases.mark("b");
    assert_eq!(
        phases.line(),
        "start phases: a 10 ms, b 250 ms (total 260 ms)"
    );
}

#[tokio::test(start_paused = true)]
async fn empty_phases_print_nothing() {
    let phases = Phases::new();
    tokio::time::advance(Duration::from_millis(40)).await;
    assert!(phases.line().is_empty());
}
