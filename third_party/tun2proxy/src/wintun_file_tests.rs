use std::path::Path;

use super::beside;

#[test]
fn wintun_path_is_next_to_the_program() {
    let exe = Path::new("apps").join("mesh").join("program.exe");
    let file = beside(&exe);
    assert_eq!(file.parent(), exe.parent());
    assert_eq!(file.file_name(), Some("wintun.dll".as_ref()));
}
