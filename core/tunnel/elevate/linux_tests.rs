use super::command::{pkexec_failure, ElevateError};

#[test]
fn pkexec_failure_codes() {
    assert!(matches!(
        pkexec_failure(Some(126)),
        Some(ElevateError::Refused)
    ));
    assert!(matches!(
        pkexec_failure(Some(127)),
        Some(ElevateError::NoAgent)
    ));
    for code in [Some(0), Some(1), None] {
        assert!(pkexec_failure(code).is_none(), "{code:?}");
    }
}
