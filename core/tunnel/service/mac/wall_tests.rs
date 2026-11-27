use std::cell::RefCell;
use std::rc::Rc;

use super::*;

#[derive(Clone, Default)]
struct Fake(Rc<RefCell<Vec<String>>>);

impl Pf for Fake {
    fn load(&self, rules: &str) -> anyhow::Result<()> {
        self.0.borrow_mut().push(format!("load\n{rules}"));
        Ok(())
    }
    fn enable(&self) -> anyhow::Result<String> {
        self.0.borrow_mut().push("enable".into());
        Ok("77".into())
    }
    fn flush(&self) -> anyhow::Result<()> {
        self.0.borrow_mut().push("flush".into());
        Ok(())
    }
    fn release(&self, token: &str) -> anyhow::Result<()> {
        self.0.borrow_mut().push(format!("release {token}"));
        Ok(())
    }
}

fn count(fake: &Fake, prefix: &str) -> usize {
    fake.0
        .borrow()
        .iter()
        .filter(|c| c.starts_with(prefix))
        .count()
}

#[test]
fn rules_block_last_pass_local() {
    let text = rules(&Hold::default());
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.last(), Some(&"block drop out quick all"));
    assert!(lines[..lines.len() - 1]
        .iter()
        .all(|l| l.starts_with("pass out quick")));
    assert!(lines.contains(&"pass out quick on lo0 all"));
    assert!(text.contains("proto { udp tcp } to any port 53"));
    assert!(text.contains("proto udp from any port 67:68 to any port 67:68"));
    for (addr, len) in local_networks() {
        assert!(text.contains(&format!("to {addr}/{len}")), "{addr}/{len}");
    }
}

#[test]
fn close_twice_enables_once() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.close(&Hold::default()).unwrap();
    wall.close(&Hold::default()).unwrap();
    assert_eq!(count(&fake, "enable"), 1);
    assert_eq!(count(&fake, "load"), 2);
}

#[test]
fn open_after_close_flushes_and_releases() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.close(&Hold::default()).unwrap();
    wall.open().unwrap();
    let calls = fake.0.borrow();
    assert_eq!(&calls[calls.len() - 2..], ["flush", "release 77"]);
}

#[test]
fn open_without_close_is_ok() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.open().unwrap();
    assert_eq!(*fake.0.borrow(), ["flush"]);
}

#[test]
fn selected_apps_per_answer() {
    let all = Fake::default();
    Wall::new(all.clone()).close(&Hold::default()).unwrap();
    let chosen = Fake::default();
    let hold = Hold {
        apps: vec!["curl".into()],
        paths: vec![],
    };
    Wall::new(chosen.clone()).close(&hold).unwrap();
    assert_eq!(*all.0.borrow(), *chosen.0.borrow());
}

#[test]
fn token_is_read_from_pfctl_output() {
    assert_eq!(
        sys::parse_token("pf enabled\nToken : 1234567\n"),
        Some("1234567".into())
    );
    assert_eq!(sys::parse_token("pf enabled\n"), None);
}
