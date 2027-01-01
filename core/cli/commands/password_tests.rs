use super::*;
use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};

#[test]
fn password_reset_names_the_unproven_page() {
    let stranger = Stranger::start(STRANGER_ANSWERS[1]);
    let dir = std::env::temp_dir().join(format!("password_proof-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("web-token"), "PERM").unwrap();
    let config = Some(dir.join("config.json"));
    let target = Target::resolve(config, Some(stranger.port)).unwrap();
    let error = reset(&target).expect_err("a stranger");
    assert!(error.contains("No token was sent."), "{error}");
}
