use super::*;

#[test]
fn deleted_network_note_quotes_the_name() {
    assert_eq!(
        net_deleted_text("work"),
        "An admin deleted \"work\". Open Members…"
    );
}

#[test]
fn deleted_network_note_without_a_name_has_a_fallback() {
    let fallback = "An admin deleted one of your towns. Open Members…";
    assert_eq!(net_deleted_text(""), fallback);
    assert_eq!(net_deleted_text("  "), fallback);
}
