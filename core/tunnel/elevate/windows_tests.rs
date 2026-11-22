use super::windows::shell_execute_mask;

#[test]
fn shell_execute_mask_has_no_ui() {
    let mask = shell_execute_mask();
    assert_eq!(mask & 0x400, 0x400, "SEE_MASK_FLAG_NO_UI");
    assert_eq!(mask & 0x100, 0x100, "SEE_MASK_NOASYNC");
}
