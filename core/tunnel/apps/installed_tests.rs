use std::path::PathBuf;

use super::installed::installed_apps;
use crate::tunnel::args_tests::tempfile_dir;

fn names(root: &[PathBuf]) -> Vec<String> {
    installed_apps(root).into_iter().map(|a| a.name).collect()
}

#[test]
fn lists_app_bundles_only() {
    let dir = tempfile_dir("apps-bundles");
    std::fs::create_dir(dir.join("A.app")).unwrap();
    std::fs::write(dir.join("b.txt"), "x").unwrap();
    std::fs::write(dir.join("C.app"), "x").unwrap();
    assert_eq!(names(std::slice::from_ref(&dir)), ["A.app"]);
    assert_eq!(
        installed_apps(std::slice::from_ref(&dir))[0].path,
        dir.join("A.app")
    );
}

#[test]
fn first_root_wins_on_same_name() {
    let one = tempfile_dir("apps-one");
    let two = tempfile_dir("apps-two");
    std::fs::create_dir(one.join("X.app")).unwrap();
    std::fs::create_dir(two.join("X.app")).unwrap();
    let apps = installed_apps(&[one.clone(), two]);
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].path, one.join("X.app"));
}

#[test]
fn sorted_case_insensitive() {
    let dir = tempfile_dir("apps-sorted");
    for n in ["beta.app", "Alpha.app", "Gamma.app"] {
        std::fs::create_dir(dir.join(n)).unwrap();
    }
    assert_eq!(names(&[dir]), ["Alpha.app", "beta.app", "Gamma.app"]);
}

#[test]
fn missing_root_is_skipped() {
    let dir = tempfile_dir("apps-missing");
    std::fs::create_dir(dir.join("A.app")).unwrap();
    assert_eq!(names(&[dir.join("nope"), dir]), ["A.app"]);
}
