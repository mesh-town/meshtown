use super::args_tests::tempfile_dir;
#[cfg(unix)]
use super::state::{create_new, read_owned, remove_if_there, PRIVATE, PUBLIC};
use super::state::{read, write, DnsBackup, ServiceDns, TunnelState};

fn sample() -> TunnelState {
    TunnelState {
        pid: 42,
        iface: "en0".into(),
        dns: DnsBackup::Services(vec![ServiceDns {
            service: "Wi-Fi".into(),
            servers: vec!["1.1.1.1".into()],
        }]),
        started: 1_700_000_000,
    }
}

#[test]
fn state_roundtrip_json() {
    let dir = tempfile_dir("roundtrip");
    let path = dir.join("state.json");
    write(&path, &sample()).unwrap();
    assert_eq!(read(&path).unwrap(), sample());
    let again = TunnelState {
        pid: 43,
        ..sample()
    };
    write(&path, &again).expect("an old file is replaced");
    assert_eq!(read(&path).unwrap(), again);
}

#[cfg(unix)]
#[test]
fn state_refuses_symlink() {
    let dir = tempfile_dir("symlink");
    let target = dir.join("victim");
    std::fs::write(&target, "keep").unwrap();
    let path = dir.join("state.json");
    std::os::unix::fs::symlink(&target, &path).unwrap();
    assert!(
        create_new(&path, PUBLIC).is_err(),
        "a link in the way is refused"
    );
    write(&path, &sample()).unwrap();
    assert_eq!(
        std::fs::read_to_string(&target).unwrap(),
        "keep",
        "the link is never written through"
    );
    assert!(read(&path).is_ok());
}

#[cfg(unix)]
#[test]
fn state_is_readable_by_the_user() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile_dir("mode");
    let path = dir.join("state.json");
    write(&path, &sample()).unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode & 0o044, 0o044, "mode {mode:o}");
    assert_eq!(mode & 0o022, 0, "mode {mode:o}");
}

#[test]
fn missing_state_is_an_error() {
    let dir = tempfile_dir("missing");
    assert!(read(&dir.join("none.json")).is_err());
}

#[cfg(unix)]
#[test]
fn restore_reads_only_its_own_files() {
    let dir = tempfile_dir("owned");
    let path = dir.join("state.json");
    write(&path, &sample()).unwrap();
    assert_eq!(read_owned(&path).unwrap(), sample());
    let link = dir.join("link.json");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    assert!(read_owned(&link).is_err(), "a link is not believed");
}

#[cfg(unix)]
#[test]
fn foreign_owner_not_believed() {
    use super::state::owner_trusted;
    assert!(owner_trusted(true, 0, 0));
    assert!(!owner_trusted(true, 501, 0), "a file of another user");
    assert!(!owner_trusted(false, 0, 0), "not a regular file");
}

#[cfg(unix)]
#[test]
fn read_owned_refuses_a_directory() {
    let dir = tempfile_dir("notfile");
    let err = read_owned(&dir).expect_err("a directory is not a state file");
    assert!(err.to_string().contains("not ours"), "{err}");
}

#[cfg(unix)]
#[test]
fn created_file_has_the_mode_asked() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile_dir("modes");
    for (name, mode) in [("public", PUBLIC), ("private", PRIVATE)] {
        let path = dir.join(name);
        create_new(&path, mode).unwrap();
        let got = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(got & 0o777, mode, "{name}");
        assert!(
            create_new(&path, mode).is_err(),
            "an existing file is refused"
        );
    }
}

#[cfg(unix)]
#[test]
fn private_file_refuses_symlink() {
    let dir = tempfile_dir("private-link");
    let target = dir.join("victim");
    std::fs::write(&target, "keep").unwrap();
    let path = dir.join("token");
    std::os::unix::fs::symlink(&target, &path).unwrap();
    assert!(create_new(&path, PRIVATE).is_err());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep");
}

#[test]
fn remove_if_there_accepts_a_missing_file() {
    let dir = tempfile_dir("remove");
    let path = dir.join("file");
    remove_if_there(&path).unwrap();
    std::fs::write(&path, "x").unwrap();
    remove_if_there(&path).unwrap();
    assert!(!path.exists());
}

#[test]
fn remove_if_there_reports_other_errors() {
    // given: a directory where a file is expected
    let dir = tempfile_dir("remove-dir");
    let sub = dir.join("sub");
    std::fs::create_dir(&sub).unwrap();
    // when, then: the error is not "not found", so it comes back
    assert!(remove_if_there(&sub).is_err());
    assert!(sub.exists());
}
