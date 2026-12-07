use std::os::unix::fs::PermissionsExt;

use super::secure_dir;

/// A link in place of the folder is refused before any mode is set: the folder it points at is not ours.
#[test]
fn secure_dir_refuses_a_link() {
    let base = std::env::temp_dir().join(format!("mt-secure-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let real = base.join("real");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o700)).unwrap();
    let link = base.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let err = secure_dir(link.to_str().unwrap()).unwrap_err();
    assert!(err.to_string().contains("is not a folder"), "{err}");
    let mode = std::fs::metadata(&real).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700, "the folder behind the link kept its mode");
    let _ = std::fs::remove_dir_all(&base);
}
