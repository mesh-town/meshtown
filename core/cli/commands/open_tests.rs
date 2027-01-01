use super::*;

fn env(root: bool, display: bool, ssh: bool, desktop_os: bool) -> BrowserEnv {
    BrowserEnv {
        root,
        display,
        ssh,
        desktop_os,
    }
}

#[test]
fn browser_decision_table() {
    let table = [
        (env(false, true, false, false), true),
        (env(false, false, false, false), false),
        (env(false, false, false, true), true),
        (env(true, true, false, false), false),
        (env(true, false, false, true), false),
        (env(false, true, true, false), false),
        (env(false, false, true, true), false),
    ];
    for (e, want) in table {
        assert_eq!(may_start_browser(&e).is_ok(), want);
    }
}

#[test]
fn tail_depends_on_password() {
    assert!(tail(false).contains(&crate::web_gui::auth::tickets::temp_ttl_text()));
    assert!(tail(true).contains("password"));
}

#[test]
fn open_names_the_unproven_page() {
    let stranger = Stranger::start(STRANGER_ANSWERS[1]);
    let target = stranger_target("open_proof", stranger.port);
    let error = open(&target, true).expect_err("a stranger").to_string();
    assert!(error.contains("No token was sent."), "{error}");
}

fn stranger_target(name: &str, port: u16) -> Target {
    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("web-token"), "PERM").unwrap();
    Target::resolve(Some(dir.join("config.json")), Some(port)).unwrap()
}

use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};
