use super::*;

#[test]
fn free_utun_skips_taken() {
    let names = |l: &[&str]| l.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert_eq!(free_utun(&names(&["utun3", "lo0"])), "utun10");
    assert_eq!(free_utun(&names(&["utun3", "utun10", "utun11"])), "utun12");
}

#[test]
fn rules_pass_named_tunnel() {
    let text = rules(&selected(), "utun12", None);
    assert!(text
        .lines()
        .any(|l| l == "pass out quick on utun12 all flags any"));
    assert!(!text.contains("on utun "));
}

#[test]
fn rules_without_apps_have_no_tunnel_pass() {
    let text = rules(&Hold::default(), "utun12", None);
    assert!(!text.contains("utun"));
}

#[test]
fn close_keeps_the_tunnel_name_while_it_runs() {
    let fake = Fake::default();
    *fake.ifaces.borrow_mut() = vec!["utun10".into()];
    let wall = Wall::new(fake.clone());
    wall.close(&selected()).unwrap();
    // The tunnel's own device now exists: the name must not move on.
    fake.ifaces.borrow_mut().push("utun11".into());
    wall.close(&selected()).unwrap();
    assert_eq!(*fake.tuns.borrow(), ["utun11", "utun11"]);
}

#[test]
fn the_tunnel_name_is_forgotten_only_when_held_stops() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    let say =
        |taken: &[&str]| *fake.ifaces.borrow_mut() = taken.iter().map(|n| n.to_string()).collect();
    let stop_fails = |on: bool| *fake.fail.borrow_mut() = on.then_some("held.stop");
    wall.close(&selected()).unwrap();
    say(&["utun10"]);
    // A stop that fails leaves the tunnel on its device: the name stays.
    stop_fails(true);
    wall.close(&Hold::default()).unwrap();
    stop_fails(false);
    wall.close(&selected()).unwrap();
    // A stop that works frees the name; the old device is still listed, so the next one is another.
    wall.close(&Hold::default()).unwrap();
    wall.close(&selected()).unwrap();
    say(&["utun10", "utun11"]);
    stop_fails(true);
    assert!(wall.open().is_err());
    stop_fails(false);
    wall.close(&selected()).unwrap();
    wall.open().unwrap();
    wall.close(&selected()).unwrap();
    assert_eq!(
        *fake.tuns.borrow(),
        ["utun10", "utun10", "utun11", "utun11", "utun12"]
    );
}

#[test]
fn close_fails_when_interfaces_cannot_be_listed() {
    let fake = Fake::default();
    *fake.unlistable.borrow_mut() = true;
    assert!(Wall::new(fake.clone()).close(&selected()).is_err());
    assert_eq!(count(&fake, "load"), 0);
    assert_eq!(count(&fake, "enable"), 0);
    assert_eq!(count(&fake, "held.start"), 0);
}

#[test]
fn failed_interface_listing_does_not_pin_the_tunnel_name() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    *fake.unlistable.borrow_mut() = true;
    assert!(wall.close(&selected()).is_err());
    *fake.unlistable.borrow_mut() = false;
    *fake.ifaces.borrow_mut() = vec!["utun10".into()];
    wall.close(&selected()).unwrap();
    assert_eq!(*fake.tuns.borrow(), ["utun11"]);
    let loaded = fake.log.borrow().iter().any(|c| c.contains("on utun11 "));
    assert!(loaded && !fake.log.borrow().iter().any(|c| c.contains("on utun10 ")));
}

#[test]
fn interface_names_lists_loopback() {
    let names = sys::interface_names().unwrap();
    assert!(names.iter().any(|n| n == "lo0"), "{names:?}");
}
