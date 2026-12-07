use std::path::PathBuf;

use super::installed::{desktop_exec, exec_program, installed_apps, list_line};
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

fn line_of(exec: &str) -> Option<String> {
    list_line(std::path::Path::new(exec))
}

#[test]
fn desktop_exec_in_bin_gives_file_name() {
    let exec = desktop_exec("[Desktop Entry]\nName=Foo\nExec=/usr/bin/foo %U\n").unwrap();
    assert_eq!(exec, "/usr/bin/foo");
    assert_eq!(line_of(&exec).as_deref(), Some("foo"));
}

#[test]
fn desktop_exec_elsewhere_gives_folder() {
    assert_eq!(line_of("/opt/x/run.sh").as_deref(), Some("/opt/x/"));
}

#[test]
fn desktop_skips_nodisplay_and_hidden() {
    for flag in ["NoDisplay=true", "Hidden=true"] {
        let text = format!("[Desktop Entry]\nExec=foo\n{flag}\n");
        assert_eq!(desktop_exec(&text), None);
    }
    let action = "[Desktop Entry]\nExec=foo\n[Desktop Action x]\nHidden=true\nExec=bar\n";
    assert_eq!(desktop_exec(action).as_deref(), Some("foo"));
}

#[test]
fn desktop_skips_flatpak_exec() {
    let dir = tempfile_dir("apps-flatpak");
    let launcher = dir.join("flatpak");
    std::fs::write(&launcher, "x").unwrap();
    let path = std::env::join_paths([&dir]).unwrap();
    assert_eq!(super::installed::resolve_in("flatpak", Some(&path)), None);
    assert_eq!(super::installed::resolve_in("missing", Some(&path)), None);
}

#[test]
fn exec_strips_env_and_field_codes() {
    assert_eq!(exec_program("env A=1 foo %U").as_deref(), Some("foo"));
    assert_eq!(
        exec_program("\"/opt/x/run\" %f").as_deref(),
        Some("/opt/x/run")
    );
    assert_eq!(exec_program("%U"), None);
}
