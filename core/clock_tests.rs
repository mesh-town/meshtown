use super::*;

#[test]
fn seconds_and_micros_agree() {
    let secs = unix_secs();
    let micros = unix_micros();
    assert!(micros > 1_700_000_000_000_000, "micros: {micros}");
    let diff = (micros / 1_000_000).abs_diff(secs);
    assert!(diff <= 1, "secs {secs} vs micros {micros}");
}
