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
fn refresh_does_not_enable_when_the_filter_cannot_be_asked() {
    let (fake, wall) = closed("203.0.113.1");
    *fake.saved.borrow_mut() = None;
    *fake.holds_fails.borrow_mut() = true;
    let seen = wall.standing().unwrap();
    assert!(wall.refresh_from(seen).is_err());
    assert_eq!(count(&fake, "enable"), 1);
    assert_eq!(wall.token.lock().unwrap().as_deref(), Some("77"));
    assert!(wall.last.lock().unwrap().is_some());
}
