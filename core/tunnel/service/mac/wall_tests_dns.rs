use super::*;

fn ips(list: &[&str]) -> Vec<IpAddr> {
    list.iter().map(|a| a.parse().unwrap()).collect()
}

fn loaded(fake: &Fake) -> String {
    let log = fake.log.borrow();
    let last = log.iter().rfind(|c| c.starts_with("load\n"));
    last.cloned().unwrap_or_default()
}

#[test]
fn rules_pass_dns_only_to_resolvers() {
    let servers = ips(&["203.0.113.53", "2001:db8::53"]);
    let text = rules(&Hold::default(), "utun12", Some(&servers));
    for ip in &servers {
        assert!(text
            .lines()
            .any(|l| l == format!("pass out quick proto tcp to {ip} port 53 flags any")));
        assert!(text
            .lines()
            .any(|l| l == format!("pass out quick proto udp to {ip} port 53")));
    }
    assert!(!text.contains("to any port 53"));
    let none = rules(&Hold::default(), "utun12", Some(&[]));
    assert!(!none.contains("port 53"));
}

#[test]
fn close_loads_rules_for_system_resolvers() {
    let fake = Fake::default();
    *fake.resolvers.borrow_mut() = Some(ips(&["203.0.113.53"]));
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    let text = loaded(&fake);
    assert!(text.contains("proto tcp to 203.0.113.53 port 53 flags any"));
    assert!(!text.contains("to any port 53"));
}

#[test]
fn close_falls_back_when_resolvers_fail() {
    let fake = Fake::default();
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    let text = loaded(&fake);
    assert!(text.contains("proto tcp to any port 53 flags any"));
    assert!(text.contains("proto udp to any port 53\n"));
}

#[test]
fn close_asks_the_resolvers_before_the_token_lock() {
    let fake = Fake::default();
    let wall = Rc::new(Wall::new(fake.clone()));
    let free = Rc::new(RefCell::new(false));
    let (inner, seen) = (Rc::clone(&wall), Rc::clone(&free));
    *fake.during.borrow_mut() = Some(Box::new(move || {
        *seen.borrow_mut() = inner.token.try_lock().is_ok();
    }));
    wall.close(&Hold::default()).unwrap();
    assert!(*free.borrow());
}
