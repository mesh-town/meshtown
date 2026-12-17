use super::*;

#[test]
fn reason_is_logged_once_per_ten_seconds() {
    let throttle = Throttle::default();
    let start = Instant::now();
    assert!(throttle.due("a", start));
    assert!(!throttle.due("a", start + Duration::from_secs(9)));
    assert!(throttle.due("b", start + Duration::from_secs(9)));
    assert!(throttle.due("a", start + Duration::from_secs(10)));
}
