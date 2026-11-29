use super::*;

#[test]
fn close_load_failure_is_reported_without_enable() {
    let fake = Fake::failing("load");
    let wall = Wall::new(fake.clone());
    assert!(wall.close(&Hold::default()).is_err());
    assert_eq!(count(&fake, "enable"), 0);
}

#[test]
fn close_after_failed_enable_enables_again() {
    let fake = Fake::failing("enable");
    let wall = Wall::new(fake.clone());
    assert!(wall.close(&Hold::default()).is_err());
    *fake.fail.borrow_mut() = None;
    wall.close(&Hold::default()).unwrap();
    assert_eq!(count(&fake, "enable"), 2);
    wall.open().unwrap();
    assert!(fake.log.borrow().contains(&"release 77".to_string()));
}

#[test]
fn open_releases_even_if_flush_fails() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.close(&Hold::default()).unwrap();
    *fake.fail.borrow_mut() = Some("flush");
    assert!(wall.open().is_err());
    assert!(fake.log.borrow().contains(&"release 77".to_string()));
}

#[test]
fn close_loads_main_rules_when_anchor_missing() {
    let fake = Fake::default();
    *fake.main.borrow_mut() = vec!["", MAIN_OK];
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    assert_eq!(
        names(&fake),
        [
            "main_rules",
            "load_main",
            "main_rules",
            "load",
            "enable",
            "held.stop"
        ]
    );
}

#[test]
fn close_fails_when_anchor_never_evaluated() {
    let fake = Fake::default();
    *fake.main.borrow_mut() = vec![""];
    let err = Wall::new(fake.clone()).close(&Hold::default()).unwrap_err();
    assert!(err.to_string().contains("com.apple/*"), "{err}");
    assert_eq!(names(&fake), ["main_rules", "load_main", "main_rules"]);
}

#[test]
fn close_skips_main_load_when_anchor_present() {
    let fake = Fake::default();
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    assert_eq!(names(&fake), ["main_rules", "load", "enable", "held.stop"]);
}

#[test]
fn close_leaves_foreign_main_rules_alone() {
    let fake = Fake::default();
    *fake.main.borrow_mut() = vec!["block drop all\n"];
    let err = Wall::new(fake.clone()).close(&Hold::default()).unwrap_err();
    assert!(err.to_string().contains("another rule set"), "{err}");
    assert_eq!(names(&fake), ["main_rules"]);
}

#[test]
fn close_refuses_main_with_scrub_anchor_only() {
    let fake = Fake::default();
    *fake.main.borrow_mut() =
        vec!["scrub-anchor \"com.apple/*\" all fragment reassemble\npass out all\n"];
    let err = Wall::new(fake.clone()).close(&Hold::default()).unwrap_err();
    assert!(err.to_string().contains("another rule set"), "{err}");
    assert_eq!(names(&fake), ["main_rules"]);
}

#[test]
fn close_main_rules_failure_changes_nothing() {
    let fake = Fake::failing("main_rules");
    assert!(Wall::new(fake.clone()).close(&Hold::default()).is_err());
    assert_eq!(names(&fake), ["main_rules"]);
}

#[test]
fn pass_rules_take_any_flags() {
    for hold in [Hold::default(), selected()] {
        let text = rules(&hold, "utun12", None);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.last(), Some(&"block drop out quick all"));
        for line in lines.iter().filter(|l| l.starts_with("pass")) {
            // `pf` takes TCP flags on TCP and on rules without a protocol, not on UDP.
            assert!(
                line.contains("flags any") || line.contains("proto udp"),
                "{line}"
            );
        }
    }
}
