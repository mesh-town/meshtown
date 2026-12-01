use super::*;

#[test]
fn token_is_read_from_pfctl_output() {
    assert_eq!(
        sys::parse_token("pf enabled\nToken : 1234567\n"),
        Some("1234567".into())
    );
    assert_eq!(sys::parse_token("pf enabled\n"), None);
}

#[test]
fn token_survives_restart() {
    let fake = Fake::default();
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    assert_eq!(fake.saved.borrow().as_deref(), Some("77"));
    let reborn = Wall::new(fake.clone());
    reborn.open().unwrap();
    assert!(fake.log.borrow().contains(&"release 77".to_string()));
    assert_eq!(*fake.saved.borrow(), None);
}

#[test]
fn close_after_restart_adopts_the_saved_token() {
    let fake = Fake::default();
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    assert_eq!(count(&fake, "enable"), 1);
}

#[test]
fn close_after_reboot_enables_anew() {
    let fake = Fake::default();
    *fake.saved.borrow_mut() = Some("5".into());
    *fake.on.borrow_mut() = false;
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    assert_eq!(count(&fake, "enable"), 1);
    assert_eq!(fake.saved.borrow().as_deref(), Some("77"));
}

#[test]
fn open_without_token_file_releases_nothing() {
    let fake = Fake::default();
    Wall::new(fake.clone()).open().unwrap();
    assert_eq!(count(&fake, "release"), 0);
}

#[test]
fn token_file_round_trip() {
    let dir = crate::tunnel::args_tests::tempfile_dir("pf-token-file");
    assert_eq!(sys::read_token_in(&dir), None);
    sys::write_token_in(&dir, Some("123")).unwrap();
    sys::write_token_in(&dir, Some("456")).unwrap();
    assert_eq!(sys::read_token_in(&dir).as_deref(), Some("456"));
    std::fs::write(dir.join("pf-token"), "1; rm").unwrap();
    assert_eq!(sys::read_token_in(&dir), None);
    sys::write_token_in(&dir, None).unwrap();
    assert!(!dir.join("pf-token").exists());
}

#[test]
fn stale_token_with_foreign_pf_enables_anew() {
    let fake = Fake::default();
    *fake.saved.borrow_mut() = Some("5".into());
    *fake.on.borrow_mut() = false;
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    assert_eq!(count(&fake, "enable"), 1);
    assert_eq!(fake.saved.borrow().as_deref(), Some("77"));
}

#[test]
fn open_with_stale_token_releases_nothing() {
    let fake = Fake::default();
    *fake.saved.borrow_mut() = Some("5".into());
    *fake.on.borrow_mut() = false;
    Wall::new(fake.clone()).open().unwrap();
    assert_eq!(count(&fake, "release"), 0);
    assert_eq!(*fake.saved.borrow(), None);
}

#[test]
fn saved_live_token_is_reused() {
    let fake = Fake::default();
    *fake.saved.borrow_mut() = Some("5".into());
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    assert_eq!(count(&fake, "enable"), 0);
}

#[test]
fn holds_in_finds_token_field() {
    let out = "No ALTQ support in kernel\nTOKENS:\nPID  Process Name  TOKEN  TIMESTAMP\n\
               1234  pfctl  18446744073709551615  1 hours ago\n";
    assert!(sys::holds_in(out, "18446744073709551615"));
    assert!(!sys::holds_in(out, "99"));
    assert!(!sys::holds_in(out, "1844674407"));
    assert!(!sys::holds_in("", "5"));
}

#[test]
fn open_forgets_token_even_if_release_fails() {
    let fake = Fake::default();
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    *fake.fail.borrow_mut() = Some("release");
    assert!(Wall::new(fake.clone()).open().is_err());
    assert_eq!(*fake.saved.borrow(), None);
    assert!(fake.log.borrow().contains(&"release 77".to_string()));
}

#[test]
fn open_releases_remembered_token_without_asking() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.close(&Hold::default()).unwrap();
    *fake.on.borrow_mut() = false;
    wall.open().unwrap();
    assert!(fake.log.borrow().contains(&"release 77".to_string()));
    assert_eq!(*fake.saved.borrow(), None);
}

fn restarted_with_saved_token() -> (Fake, Wall<Fake>) {
    let fake = Fake::default();
    *fake.saved.borrow_mut() = Some("5".into());
    let wall = Wall::new(fake.clone());
    (fake, wall)
}

#[test]
fn open_after_restart_releases_the_saved_live_token() {
    let (fake, wall) = restarted_with_saved_token();
    wall.open().unwrap();
    assert_eq!(count(&fake, "flush"), 1);
    assert!(fake.log.borrow().contains(&"release 5".to_string()));
    assert_eq!(*fake.saved.borrow(), None);
    assert_eq!(count(&fake, "enable"), 0);
}

#[test]
fn restart_close_then_open_gives_the_saved_token_back() {
    let (fake, wall) = restarted_with_saved_token();
    wall.close(&selected()).unwrap();
    assert_eq!(count(&fake, "enable"), 0);
    assert_eq!(count(&fake, "load"), 1);
    wall.open().unwrap();
    assert!(fake.log.borrow().contains(&"release 5".to_string()));
    assert!(!fake.log.borrow().contains(&"release 77".to_string()));
    assert_eq!(*fake.saved.borrow(), None);
}

#[test]
fn close_enables_and_releases_the_saved_token_when_the_filter_cannot_be_asked() {
    let fake = Fake::default();
    *fake.saved.borrow_mut() = Some("5".into());
    *fake.holds_fails.borrow_mut() = true;
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    assert_eq!(count(&fake, "enable"), 1);
    assert!(fake.log.borrow().contains(&"release 5".to_string()));
    assert_eq!(fake.saved.borrow().as_deref(), Some("77"));
}

#[test]
fn open_releases_a_saved_token_when_the_filter_cannot_be_asked() {
    let fake = Fake::default();
    *fake.saved.borrow_mut() = Some("5".into());
    *fake.holds_fails.borrow_mut() = true;
    Wall::new(fake.clone()).open().unwrap();
    assert!(fake.log.borrow().contains(&"release 5".to_string()));
    assert_eq!(*fake.saved.borrow(), None);
}
