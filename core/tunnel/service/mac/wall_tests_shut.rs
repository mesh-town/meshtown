use super::*;

fn last_load(fake: &Fake) -> String {
    let log = fake.log.borrow();
    log.iter()
        .rev()
        .find(|c| c.starts_with("load"))
        .cloned()
        .unwrap_or_default()
}

#[test]
fn shut_loads_the_anchor_without_held() {
    let fake = Fake::default();
    Wall::new(fake.clone()).shut(&selected()).unwrap();
    assert_eq!(count(&fake, "load\n"), 1);
    assert_eq!(count(&fake, "enable"), 1);
    assert_eq!(count(&fake, "held."), 0);
}

#[test]
fn shut_leaves_the_wall_standing() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.shut(&selected()).unwrap();
    let (hold, tun, _) = wall.standing().unwrap();
    assert_eq!((hold, tun), (selected(), "utun10".to_string()));
}

#[test]
fn shut_then_close_keeps_the_tunnel_name() {
    let fake = Fake::default();
    *fake.ifaces.borrow_mut() = vec!["utun10".into()];
    let wall = Wall::new(fake.clone());
    wall.shut(&selected()).unwrap();
    // The node's tunnel went down; its device is gone.
    fake.ifaces.borrow_mut().clear();
    wall.close(&selected()).unwrap();
    assert_eq!(*fake.tuns.borrow(), ["utun11"]);
    let loads: Vec<String> = fake
        .log
        .borrow()
        .iter()
        .filter(|c| c.starts_with("load\n"))
        .cloned()
        .collect();
    assert_eq!(loads.len(), 2);
    assert!(loads.iter().all(|l| l.contains("on utun11 ")));
}

#[test]
fn shut_then_close_enables_once() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.shut(&selected()).unwrap();
    wall.close(&selected()).unwrap();
    assert_eq!(count(&fake, "enable"), 1);
    assert_eq!(
        fake.log.borrow().last().map(String::as_str),
        Some("held.start")
    );
}

#[test]
fn shut_then_close_all_apps_stops_held() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.shut(&selected()).unwrap();
    wall.close(&Hold::default()).unwrap();
    assert!(!last_load(&fake).contains("on utun"));
    assert_eq!(count(&fake, "held.stop"), 1);
}

#[test]
fn shut_then_open_flushes_and_releases() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.shut(&selected()).unwrap();
    wall.open().unwrap();
    assert_eq!(count(&fake, "flush"), 1);
    assert_eq!(count(&fake, "release"), 1);
    assert!(wall.standing().is_none());
}

#[test]
fn shut_fails_without_the_anchor() {
    let fake = Fake::default();
    *fake.main.borrow_mut() = vec!["scrub-anchor \"com.apple/*\" all\n"];
    assert!(Wall::new(fake.clone()).shut(&selected()).is_err());
    assert_eq!(count(&fake, "enable"), 0);
}

#[test]
fn shut_names_the_dns_servers() {
    let fake = Fake::default();
    *fake.resolvers.borrow_mut() = Some(vec!["203.0.113.53".parse().unwrap()]);
    Wall::new(fake.clone()).shut(&selected()).unwrap();
    let text = last_load(&fake);
    assert!(text.contains("pass out quick proto udp to 203.0.113.53 port 53"));
    assert!(!text.contains("to any port 53"));
}
