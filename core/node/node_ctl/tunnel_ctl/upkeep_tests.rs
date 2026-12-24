use super::silent_state;

#[test]
fn silent_state_without_reason_names_the_state() {
    assert_eq!(silent_state("starting", ""), "state starting");
}

#[test]
fn silent_state_with_reason_adds_the_reason() {
    assert_eq!(
        silent_state("failed", "no adapter"),
        "state failed: no adapter"
    );
}
