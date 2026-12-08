use std::cell::RefCell;

use super::*;

fn ips(list: &[&str]) -> Option<Vec<IpAddr>> {
    Some(list.iter().map(|a| a.parse().unwrap()).collect())
}

fn hold() -> Hold {
    Hold::default()
}

/// A record with the table loaded for the server `first`.
fn closed(first: &str) -> Mutex<Option<Loaded>> {
    let standing = Mutex::new(None);
    close_noted(&standing, &hold(), ips(&[first]).as_deref(), |_, _| Ok(())).unwrap();
    standing
}

#[test]
fn refresh_reloads_when_resolvers_change() {
    let standing = Mutex::new(None);
    let listed = Hold {
        apps: vec!["a.exe".to_string()],
        paths: vec![],
    };
    let first = ips(&["203.0.113.1"]);
    close_noted(&standing, &listed, first.as_deref(), |_, _| Ok(())).unwrap();
    let loaded = RefCell::new(Vec::new());
    let load = |h: &Hold, dns: Option<&[IpAddr]>| {
        loaded.borrow_mut().push(table_text(h, dns));
        Ok(())
    };
    let did = refresh_with(&standing, || ips(&["203.0.113.2"]), load).unwrap();
    assert!(did);
    let texts = loaded.borrow();
    let second = ips(&["203.0.113.2"]);
    assert_eq!(texts.len(), 1);
    assert_eq!(texts[0], table_text(&listed, second.as_deref()));
    assert_ne!(texts[0], table_text(&hold(), second.as_deref()));
    // the record follows: the same servers again do nothing
    let again = refresh_with(&standing, || ips(&["203.0.113.2"]), |_, _| panic!("loaded")).unwrap();
    assert!(!again);
}

#[test]
fn refresh_keeps_table_without_servers() {
    let standing = closed("203.0.113.1");
    let before = standing.lock().unwrap().clone();
    let did = refresh_with(&standing, || None, |_, _| panic!("loaded")).unwrap();
    assert!(!did);
    assert_eq!(*standing.lock().unwrap(), before);
    assert!(before.unwrap().1.contains("203.0.113.1"));
}

#[test]
fn refresh_skips_when_opened_meanwhile() {
    let standing = closed("203.0.113.1");
    let servers = || {
        open_noted(&standing, || Ok(())).unwrap();
        ips(&["203.0.113.2"])
    };
    let did = refresh_with(&standing, servers, |_, _| panic!("loaded")).unwrap();
    assert!(!did);
    assert_eq!(*standing.lock().unwrap(), None);
}

#[test]
fn refresh_keeps_same_text() {
    let standing = closed("203.0.113.1");
    let did = refresh_with(&standing, || ips(&["203.0.113.1"]), |_, _| panic!("loaded")).unwrap();
    assert!(!did);
}

#[test]
fn refresh_skips_open_wall() {
    let standing = closed("203.0.113.1");
    open_noted(&standing, || Ok(())).unwrap();
    let asked = RefCell::new(false);
    let servers = || {
        *asked.borrow_mut() = true;
        ips(&["203.0.113.2"])
    };
    let did = refresh_with(&standing, servers, |_, _| panic!("loaded")).unwrap();
    assert!(!did && !*asked.borrow());
}

#[test]
fn failed_load_keeps_the_record_to_retry() {
    let standing = closed("203.0.113.1");
    let fail = |_: &Hold, _: Option<&[IpAddr]>| Err(anyhow::anyhow!("nft failed"));
    assert!(refresh_with(&standing, || ips(&["203.0.113.2"]), fail).is_err());
    let did = refresh_with(&standing, || ips(&["203.0.113.2"]), |_, _| Ok(())).unwrap();
    assert!(did);
}
