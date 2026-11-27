use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::*;

const MAIN_OK: &str = "scrub-anchor \"com.apple/*\" all\nanchor \"com.apple/*\" all\n";

/// A filter that records its calls; `fail` names the call that fails, `main` the answers of `main_rules`
/// in turn (the last one repeats).
#[derive(Clone)]
struct Fake {
    log: Rc<RefCell<Vec<String>>>,
    fail: Rc<RefCell<Option<&'static str>>>,
    main: Rc<RefCell<Vec<&'static str>>>,
}

impl Default for Fake {
    fn default() -> Self {
        Self {
            log: Rc::default(),
            fail: Rc::default(),
            main: Rc::new(RefCell::new(vec![MAIN_OK])),
        }
    }
}

impl Fake {
    fn failing(call: &'static str) -> Self {
        let fake = Self::default();
        *fake.fail.borrow_mut() = Some(call);
        fake
    }

    fn call(&self, name: &'static str, entry: String) -> anyhow::Result<()> {
        self.log.borrow_mut().push(entry);
        let failed = *self.fail.borrow() == Some(name);
        anyhow::ensure!(!failed, "{name} failed");
        Ok(())
    }
}

impl Pf for Fake {
    fn main_rules(&self) -> anyhow::Result<String> {
        self.call("main_rules", "main_rules".into())?;
        let mut main = self.main.borrow_mut();
        let text = if main.len() > 1 {
            main.remove(0)
        } else {
            main[0]
        };
        Ok(text.to_string())
    }
    fn load_main(&self) -> anyhow::Result<()> {
        self.call("load_main", "load_main".into())
    }
    fn load(&self, rules: &str) -> anyhow::Result<()> {
        self.call("load", format!("load\n{rules}"))
    }
    fn enable(&self) -> anyhow::Result<String> {
        self.call("enable", "enable".into())?;
        Ok("77".into())
    }
    fn flush(&self) -> anyhow::Result<()> {
        self.call("flush", "flush".into())
    }
    fn release(&self, token: &str) -> anyhow::Result<()> {
        self.call("release", format!("release {token}"))
    }
}

impl Held for Fake {
    fn start(&self, _hold: &Hold) {
        self.log.borrow_mut().push("held.start".into());
    }
    fn stop(&self) -> anyhow::Result<()> {
        self.call("held.stop", "held.stop".into())
    }
}

fn selected() -> Hold {
    Hold {
        apps: vec!["curl".into()],
        paths: vec![],
    }
}

fn count(fake: &Fake, prefix: &str) -> usize {
    fake.log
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
    let calls = fake.log.borrow();
    assert_eq!(&calls[calls.len() - 2..], ["flush", "release 77"]);
}

#[test]
fn open_without_close_is_ok() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.open().unwrap();
    assert_eq!(*fake.log.borrow(), ["held.stop", "flush"]);
}

#[test]
fn selected_passes_tunnel_and_root() {
    let extra = [
        "pass out quick on utun all",
        "pass out quick proto { tcp udp } all user root",
    ];
    let all = rules(&Hold::default());
    let chosen = rules(&selected());
    let lines: Vec<&str> = chosen.lines().collect();
    let n = lines.len();
    assert_eq!(lines[n - 1], "block drop out quick all");
    assert_eq!(lines[n - 3..n - 1], extra);
    assert_eq!(all.lines().count() + 2, n);
    assert!(extra.iter().all(|l| !all.contains(l)));
    assert!(lines[..n - 3].iter().all(|l| all.contains(l)));
}

#[test]
fn close_selected_starts_held_after_load() {
    let fake = Fake::default();
    Wall::new(fake.clone()).close(&selected()).unwrap();
    let calls = names(&fake);
    let at = |name: &str| calls.iter().position(|c| c == name).unwrap();
    assert!(at("load") < at("enable") && at("enable") < at("held.start"));
    assert_eq!(calls.last().map(String::as_str), Some("held.start"));
}

#[test]
fn close_all_apps_does_not_start_held() {
    let fake = Fake::default();
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    assert_eq!(count(&fake, "held.start"), 0);
}

#[test]
fn close_all_apps_stops_held() {
    let fake = Fake::default();
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    assert_eq!(names(&fake).last().map(String::as_str), Some("held.stop"));
    assert!(names(&fake).contains(&"enable".to_string()));
}

#[test]
fn close_all_apps_keeps_wall_when_held_does_not_stop() {
    let fake = Fake::failing("held.stop");
    Wall::new(fake.clone()).close(&Hold::default()).unwrap();
    assert_eq!(count(&fake, "load"), 1);
    assert_eq!(count(&fake, "release") + count(&fake, "flush"), 0);
}

#[test]
fn blocking_runs_directly_on_current_thread() {
    assert_eq!(blocking(|| 7), 7);
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    assert_eq!(rt.block_on(async { blocking(|| 7) }), 7);
}

#[test]
fn blocking_frees_the_worker_on_multi_thread() {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let seen = rt.block_on(async {
        let (tx, rx) = tokio::sync::oneshot::channel();
        crate::node::output::spawn(async move {
            let flag = Arc::new(AtomicBool::new(false));
            let set = flag.clone();
            crate::node::output::spawn(async move { set.store(true, SeqCst) });
            let seen = blocking(|| {
                std::thread::sleep(std::time::Duration::from_millis(300));
                flag.load(SeqCst)
            });
            let _ = tx.send(seen);
        });
        rx.await.unwrap()
    });
    assert!(seen);
}

#[test]
fn open_stops_held_before_flush() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.close(&selected()).unwrap();
    wall.open().unwrap();
    let calls = fake.log.borrow();
    assert_eq!(
        &calls[calls.len() - 3..],
        ["held.stop", "flush", "release 77"]
    );
}

#[test]
fn open_fails_when_held_does_not_stop() {
    let fake = Fake::default();
    let wall = Wall::new(fake.clone());
    wall.close(&selected()).unwrap();
    *fake.fail.borrow_mut() = Some("held.stop");
    assert!(wall.open().is_err());
    assert_eq!(count(&fake, "flush"), 0);
    assert_eq!(count(&fake, "release"), 0);
}

#[test]
fn token_is_read_from_pfctl_output() {
    assert_eq!(
        sys::parse_token("pf enabled\nToken : 1234567\n"),
        Some("1234567".into())
    );
    assert_eq!(sys::parse_token("pf enabled\n"), None);
}

fn names(fake: &Fake) -> Vec<String> {
    fake.log
        .borrow()
        .iter()
        .map(|c| c.lines().next().unwrap_or("").to_string())
        .collect()
}

#[test]
fn rules_family_matches_address() {
    let text = rules(&Hold::default());
    for (addr, len) in local_networks() {
        let family = if addr.is_ipv4() { "inet" } else { "inet6" };
        let line = format!("pass out quick {family} to {addr}/{len}");
        assert!(text.lines().any(|l| l == line), "{line}");
    }
    assert!(text
        .lines()
        .any(|l| l == "pass out quick inet to 10.0.0.0/8"));
    assert!(text
        .lines()
        .any(|l| l == "pass out quick inet6 to fe80::/10"));
}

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
