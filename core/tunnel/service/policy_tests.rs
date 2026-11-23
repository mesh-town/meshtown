use super::{is_sid, merge_users, pipe_sddl, under, USER_PIPE_ACCESS};

#[test]
fn sddl_is_system_and_users_only() {
    let users = vec!["S-1-5-21-1-2-3-1001".to_string()];
    assert_eq!(
        pipe_sddl(&users).as_deref(),
        Some("D:P(A;;GA;;;SY)(A;;0x12019b;;;S-1-5-21-1-2-3-1001)")
    );
    assert_eq!(pipe_sddl(&[]), None);
}

#[test]
fn sid_with_sddl_text_is_refused() {
    assert!(!is_sid("S-1-5-21-1)(A;;GA;;;WD"));
    assert!(!is_sid("WD"));
    assert!(!is_sid(""));
    assert!(is_sid("S-1-5-21-1-2-3"));
    assert_eq!(pipe_sddl(&["S-1-5-21-1)(A;;GA;;;WD".to_string()]), None);
}

#[test]
fn exe_outside_program_files_is_refused() {
    let dir = r"C:\Program Files";
    assert!(!under(r"C:\Program Files Evil\m.exe", dir));
    assert!(!under(r"C:\Program Files\..\Users\a\m.exe", dir));
    assert!(!under(r"\\srv\Program Files\m.exe", dir));
    assert!(!under(r"C:\Program Files", dir));
    assert!(under(r"c:\program files\Mesh Town\meshtown.exe", dir));
}

#[test]
fn merge_adds_a_valid_sid_once() {
    let one = vec!["S-1-5-21-1-2-3-1001".to_string()];
    let both = merge_users(&one, "S-1-5-21-1-2-3-1002");
    assert_eq!(both.len(), 2);
    assert_eq!(merge_users(&both, "s-1-5-21-1-2-3-1002"), both);
    assert_eq!(merge_users(&one, "WD"), one);
}

#[test]
fn sid_guards_each_part() {
    let injected = "SY)(A;;GA;;;WD)(A;;GA;;;S-1-5-21";
    assert!(!is_sid(injected));
    assert_eq!(pipe_sddl(&[injected.to_string()]), None);
    assert!(!is_sid("s-1-5-21-1"));
    assert!(!is_sid("S-2-5-21"));
    assert!(!is_sid("S-1-5"));
    assert!(!is_sid("S-1"));
    assert!(!is_sid("S"));
    assert!(!is_sid("S-1-5--21"));
    assert!(!is_sid(&format!("S-1-5{}", "-1".repeat(90))));
}

#[test]
fn exe_with_names_windows_trims_is_refused() {
    let dir = r"C:\Program Files";
    assert!(!under(r"C:\Program Files\.. \Users\a\m.exe", dir));
    assert!(!under(r"C:\Program Files\Mesh Town\meshtown.exe.", dir));
    assert!(!under(r"C:\Program Files\Mesh Town\meshtown.exe:x", dir));
    assert!(!under(r"\Program Files\m.exe", r"\Program Files"));
}

#[test]
fn merge_drops_repeats() {
    let a = "S-1-5-21-1-2-3-1001".to_string();
    let both = vec![a.clone(), "S-1-5-21-1-2-3-1002".to_string()];
    assert_eq!(merge_users(&both, "S-1-5-21-1-2-3-1002"), both);
    assert_eq!(merge_users(&[a.clone(), a.clone()], &a), vec![a]);
}

#[test]
fn user_pipe_access_cannot_create_instances() {
    assert_eq!(USER_PIPE_ACCESS & 0x4, 0);
    let sddl = pipe_sddl(&["S-1-5-21-1-2-3-1001".to_string()]).unwrap();
    assert!(sddl.contains(&format!("{:#x}", USER_PIPE_ACCESS)));
}
