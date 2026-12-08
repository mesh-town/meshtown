use super::*;

fn ips(list: &[&str]) -> Vec<IpAddr> {
    list.iter().map(|a| a.parse().unwrap()).collect()
}

fn answer(fake: &Fake, list: &[&str]) {
    *fake.resolvers.borrow_mut() = Some(ips(list));
}

fn loaded(fake: &Fake) -> String {
    let log = fake.log.borrow();
    let last = log.iter().rfind(|c| c.starts_with("load\n"));
    last.cloned().unwrap_or_default()
}

/// A wall closed over a fake whose system names the server `first`.
fn closed(first: &str) -> (Fake, Wall<Fake>) {
    let fake = Fake::default();
    answer(&fake, &[first]);
    let wall = Wall::new(fake.clone());
    wall.close(&Hold::default()).unwrap();
    (fake, wall)
}

#[test]
fn refresh_with_the_wall_open_touches_nothing() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.refresh();
    assert!(fake.log.borrow().is_empty());
    wall.close(&Hold::default()).unwrap();
    wall.open().unwrap();
    let before = (fake.log.borrow().len(), *fake.asked.borrow());
    wall.refresh();
    assert_eq!((fake.log.borrow().len(), *fake.asked.borrow()), before);
    assert_eq!(count(&fake, "enable"), 1);
}

#[test]
fn refresh_without_change_does_nothing() {
    let (fake, wall) = closed("203.0.113.1");
    wall.refresh();
    assert_eq!(count(&fake, "load"), 1);
    assert_eq!(count(&fake, "enable"), 1);
}

#[test]
fn refresh_reloads_when_resolvers_change() {
    let (fake, wall) = closed("203.0.113.1");
    answer(&fake, &["203.0.113.2"]);
    wall.refresh();
    let text = loaded(&fake);
    assert_eq!(count(&fake, "load"), 2);
    assert!(text.contains("203.0.113.2") && !text.contains("203.0.113.1"));
    assert_eq!(count(&fake, "enable"), 1);
}

#[test]
fn refresh_keeps_the_hold_tunnel_pass() {
    let fake = Fake::default();
    answer(&fake, &["203.0.113.1"]);
    *fake.ifaces.borrow_mut() = vec!["utun3".into()];
    let wall = Wall::new(fake.clone());
    wall.close(&selected()).unwrap();
    let (started, listed) = (count(&fake, "held.start"), fake.tuns.borrow().len());
    answer(&fake, &["203.0.113.2"]);
    wall.refresh();
    assert!(loaded(&fake).contains("pass out quick on utun10 all flags any"));
    assert_eq!(count(&fake, "held.start"), started);
    assert_eq!(count(&fake, "held.stop"), 0);
    assert_eq!(fake.tuns.borrow().len(), listed);
}

#[test]
fn refresh_falls_back_once_when_resolvers_fail() {
    let (fake, wall) = closed("203.0.113.1");
    *fake.resolvers.borrow_mut() = None;
    wall.refresh();
    assert_eq!(count(&fake, "load"), 2);
    assert!(loaded(&fake).contains("to any port 53"));
    wall.refresh();
    assert_eq!(count(&fake, "load"), 2);
}

#[test]
fn failed_refresh_keeps_the_wall_and_retries() {
    let (fake, wall) = closed("203.0.113.1");
    answer(&fake, &["203.0.113.2"]);
    *fake.fail.borrow_mut() = Some("load");
    wall.refresh();
    assert_eq!(count(&fake, "load"), 2);
    *fake.fail.borrow_mut() = None;
    wall.refresh();
    assert_eq!(count(&fake, "load"), 3);
    assert!(loaded(&fake).contains("203.0.113.2"));
    wall.open().unwrap();
    assert!(fake.log.borrow().contains(&"release 77".to_string()));
}

#[test]
fn refresh_enables_again_when_the_token_is_gone() {
    let (fake, wall) = closed("203.0.113.1");
    let seen = fake.log.borrow().len();
    *fake.on.borrow_mut() = false;
    wall.refresh();
    let after: Vec<String> = names(&fake).split_off(seen);
    assert_eq!(after, ["main_rules", "load", "enable"]);
    assert_eq!(count(&fake, "enable"), 2);
    assert_eq!(fake.saved.borrow().as_deref(), Some("77"));
    wall.open().unwrap();
    assert!(fake.log.borrow().contains(&"release 77".to_string()));
}

#[test]
fn refresh_does_not_enable_over_a_foreign_main_set() {
    let (fake, wall) = closed("203.0.113.1");
    *fake.on.borrow_mut() = false;
    *fake.main.borrow_mut() = vec!["block all\n"];
    wall.refresh();
    assert_eq!(count(&fake, "enable"), 1);
    assert_eq!(count(&fake, "load"), 1);
}

#[test]
fn refresh_skips_a_look_overtaken_by_close() {
    let fake = Fake::default();
    answer(&fake, &["203.0.113.1"]);
    let wall = Rc::new(Wall::new(fake.clone()));
    wall.close(&Hold::default()).unwrap();
    answer(&fake, &["203.0.113.2"]);
    let inner = Rc::clone(&wall);
    *fake.during.borrow_mut() = Some(Box::new(move || inner.close(&selected()).unwrap()));
    wall.refresh();
    assert_eq!(count(&fake, "load"), 2);
    assert!(loaded(&fake).contains("pass out quick on utun10 all flags any"));
    wall.refresh();
    assert_eq!(count(&fake, "load"), 2);
}

#[test]
fn refresh_keeps_the_new_token_after_rearm() {
    let fake = Fake::default();
    answer(&fake, &["203.0.113.1"]);
    *fake.saved.borrow_mut() = Some("5".into());
    let wall = Wall::new(fake.clone());
    wall.close(&Hold::default()).unwrap();
    assert_eq!(count(&fake, "enable"), 0);
    *fake.on.borrow_mut() = false;
    wall.refresh();
    assert_eq!(count(&fake, "enable"), 1);
    wall.open().unwrap();
    assert!(fake.log.borrow().contains(&"release 77".to_string()));
    assert!(!fake.log.borrow().contains(&"release 5".to_string()));
}

#[test]
fn refresh_enables_and_releases_the_old_token_when_the_filter_cannot_be_asked() {
    let (fake, wall) = closed("203.0.113.1");
    *fake.holds_fails.borrow_mut() = true;
    let seen = wall.standing().unwrap();
    assert!(wall.refresh_from(seen).is_err());
    assert_eq!(count(&fake, "enable"), 2);
    assert!(fake.log.borrow().contains(&"release 77".to_string()));
    assert_eq!(wall.token.lock().unwrap().as_deref(), Some("77"));
    assert_eq!(fake.saved.borrow().as_deref(), Some("77"));
}

#[test]
fn looks_without_an_answer_keep_one_reference() {
    let (fake, wall) = closed("203.0.113.1");
    *fake.holds_fails.borrow_mut() = true;
    for _ in 0..3 {
        wall.refresh();
        assert_eq!(count(&fake, "enable") - count(&fake, "release"), 1);
    }
}

/// What `tracing` writes on this thread while `f` runs.
#[derive(Clone, Default)]
struct Written(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Written {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn written(f: impl FnOnce()) -> String {
    let out = Written::default();
    let to = out.clone();
    let log = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || to.clone())
        .finish();
    tracing::subscriber::with_default(log, f);
    let bytes = out.0.lock().unwrap().clone();
    String::from_utf8(bytes).unwrap()
}

/// Makes the look fail the same way every time: the filter lost the token and the main set cannot be read.
fn break_look(fake: &Fake, broken: bool) {
    *fake.on.borrow_mut() = !broken;
    *fake.fail.borrow_mut() = broken.then_some("main_rules");
}

#[test]
fn a_failed_look_warns_once_until_a_good_look() {
    let (fake, wall) = closed("203.0.113.1");
    let text = written(|| {
        break_look(&fake, true);
        wall.refresh();
        wall.refresh();
        break_look(&fake, false);
        wall.refresh();
        break_look(&fake, true);
        wall.refresh();
    });
    assert_eq!(text.matches("cannot refresh the protection").count(), 2);
}

#[test]
fn looks_without_an_answer_warn_once_a_minute() {
    let (fake, wall) = closed("203.0.113.1");
    *fake.holds_fails.borrow_mut() = true;
    let text = written(|| (0..3).for_each(|_| wall.refresh()));
    assert_eq!(text.matches("WARN").count(), 1, "{text}");
}

#[test]
fn a_look_with_the_wall_open_resets_the_warning() {
    let (fake, wall) = closed("203.0.113.1");
    let text = written(|| {
        break_look(&fake, true);
        wall.refresh();
        break_look(&fake, false);
        wall.open().unwrap();
        wall.refresh();
        wall.close(&Hold::default()).unwrap();
        break_look(&fake, true);
        wall.refresh();
    });
    assert_eq!(
        text.matches("cannot refresh the protection").count(),
        2,
        "{text}"
    );
}

/// Sets the token in memory to `token`, the file to `file`, and makes the question about the token fail.
fn lose_track(fake: &Fake, wall: &Wall<Fake>, token: &str, file: Option<&str>) {
    *wall.token.lock().unwrap() = Some(token.to_string());
    *fake.saved.borrow_mut() = file.map(str::to_string);
    *fake.holds_fails.borrow_mut() = true;
}

#[test]
fn refresh_gives_back_a_memory_token_the_file_lost() {
    let (fake, wall) = closed("203.0.113.1");
    lose_track(&fake, &wall, "5", None);
    let enabled = count(&fake, "enable");
    wall.refresh();
    assert_eq!(count(&fake, "enable") - enabled, 1);
    assert_eq!(
        fake.log
            .borrow()
            .iter()
            .filter(|c| *c == "release 5")
            .count(),
        1
    );
    assert_eq!(wall.token.lock().unwrap().as_deref(), Some("77"));
    assert_eq!(fake.saved.borrow().as_deref(), Some("77"));
}

#[test]
fn refresh_gives_back_a_memory_token_that_differs_from_the_file() {
    let (fake, wall) = closed("203.0.113.1");
    lose_track(&fake, &wall, "5", Some("9"));
    let enabled = count(&fake, "enable");
    wall.refresh();
    let log = fake.log.borrow();
    let given = |t: &str| log.iter().filter(|c| **c == format!("release {t}")).count();
    assert_eq!((given("5"), given("9")), (1, 1));
    // Two tokens were out (5 and 9); one is left.
    assert_eq!(
        2 + (count(&fake, "enable") - enabled) - count(&fake, "release"),
        1
    );
}

fn given(fake: &Fake, token: &str) -> usize {
    let entry = format!("release {token}");
    fake.log.borrow().iter().filter(|c| **c == entry).count()
}

#[test]
fn refresh_gives_back_a_memory_token_equal_to_the_file_once() {
    let (fake, wall) = closed("203.0.113.1");
    lose_track(&fake, &wall, "5", Some("5"));
    let enabled = count(&fake, "enable");
    wall.refresh();
    assert_eq!(given(&fake, "5"), 1);
    assert_eq!(count(&fake, "enable") - enabled, 1);
    assert_eq!(wall.token.lock().unwrap().as_deref(), Some("77"));
    assert_eq!(fake.saved.borrow().as_deref(), Some("77"));
}

#[test]
fn refresh_keeps_a_fresh_token_equal_to_the_memory_one() {
    let (fake, wall) = closed("203.0.113.1");
    lose_track(&fake, &wall, "77", None);
    let before = given(&fake, "77");
    wall.refresh();
    assert_eq!(given(&fake, "77"), before);
    assert_eq!(wall.token.lock().unwrap().as_deref(), Some("77"));
    assert_eq!(fake.saved.borrow().as_deref(), Some("77"));
}

#[test]
fn refresh_does_not_give_back_a_token_the_filter_lost() {
    let (fake, wall) = closed("203.0.113.1");
    *wall.token.lock().unwrap() = Some("5".to_string());
    *fake.saved.borrow_mut() = None;
    *fake.on.borrow_mut() = false;
    let enabled = count(&fake, "enable");
    wall.refresh();
    assert_eq!(given(&fake, "5"), 0);
    assert_eq!(count(&fake, "enable") - enabled, 1);
    assert_eq!(wall.token.lock().unwrap().as_deref(), Some("77"));
}
