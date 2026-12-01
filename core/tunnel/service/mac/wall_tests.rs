use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::*;

const MAIN_OK: &str = "scrub-anchor \"com.apple/*\" all\nanchor \"com.apple/*\" all\n";

type Hook = Box<dyn FnOnce()>;

/// A filter that records its calls; `fail` names the call that fails, `main` the answers of `main_rules`
/// in turn (the last one repeats).
#[derive(Clone)]
struct Fake {
    log: Rc<RefCell<Vec<String>>>,
    fail: Rc<RefCell<Option<&'static str>>>,
    main: Rc<RefCell<Vec<&'static str>>>,
    /// The token file of the data directory: shared by the clones, so a new `Wall` over a clone sees it.
    saved: Rc<RefCell<Option<String>>>,
    /// Whether the filter holds the saved token (false: the token is void or the filter is on for others).
    on: Rc<RefCell<bool>>,
    /// The interfaces the system has, and the devices the hold tunnel was started on.
    ifaces: Rc<RefCell<Vec<String>>>,
    /// Whether listing the interfaces fails.
    unlistable: Rc<RefCell<bool>>,
    tuns: Rc<RefCell<Vec<String>>>,
    /// The DNS servers the system names (none: reading them fails) and how many times they were asked for.
    resolvers: Rc<RefCell<Option<Vec<IpAddr>>>>,
    asked: Rc<RefCell<usize>>,
    /// Runs once inside the next `resolvers` call, to act while the lookup is in flight.
    during: Rc<RefCell<Option<Hook>>>,
    /// Whether asking `holds` fails.
    holds_fails: Rc<RefCell<bool>>,
}

impl Default for Fake {
    fn default() -> Self {
        Self {
            log: Rc::default(),
            fail: Rc::default(),
            main: Rc::new(RefCell::new(vec![MAIN_OK])),
            saved: Rc::default(),
            on: Rc::new(RefCell::new(true)),
            ifaces: Rc::default(),
            unlistable: Rc::default(),
            tuns: Rc::default(),
            resolvers: Rc::default(),
            asked: Rc::default(),
            during: Rc::default(),
            holds_fails: Rc::default(),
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
    fn holds(&self, _token: &str) -> anyhow::Result<bool> {
        anyhow::ensure!(!*self.holds_fails.borrow(), "holds failed");
        Ok(*self.on.borrow())
    }
    fn interfaces(&self) -> anyhow::Result<Vec<String>> {
        anyhow::ensure!(!*self.unlistable.borrow(), "interfaces cannot be listed");
        Ok(self.ifaces.borrow().clone())
    }
    fn resolvers(&self) -> anyhow::Result<Vec<IpAddr>> {
        *self.asked.borrow_mut() += 1;
        let hook = self.during.borrow_mut().take();
        if let Some(f) = hook {
            f();
        }
        let servers = self.resolvers.borrow().clone();
        servers.ok_or_else(|| anyhow::anyhow!("the DNS servers cannot be read"))
    }
    fn saved_token(&self) -> Option<String> {
        self.saved.borrow().clone()
    }
    fn save_token(&self, token: Option<&str>) -> anyhow::Result<()> {
        *self.saved.borrow_mut() = token.map(str::to_string);
        Ok(())
    }
}

impl Held for Fake {
    fn start(&self, _hold: &Hold, tun: &str) {
        self.tuns.borrow_mut().push(tun.to_string());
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
    let text = rules(&Hold::default(), "utun12", None);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.last(), Some(&"block drop out quick all"));
    assert!(lines[..lines.len() - 1]
        .iter()
        .all(|l| l.starts_with("pass out quick")));
    assert!(lines.contains(&"pass out quick on lo0 all flags any"));
    assert!(text.contains("proto tcp to any port 53 flags any"));
    assert!(text.contains("proto udp to any port 53\n"));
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
        "pass out quick on utun12 all flags any",
        "pass out quick proto tcp all user root flags any",
        "pass out quick proto udp all user root",
    ];
    let all = rules(&Hold::default(), "utun12", None);
    let chosen = rules(&selected(), "utun12", None);
    let lines: Vec<&str> = chosen.lines().collect();
    let n = lines.len();
    assert_eq!(lines[n - 1], "block drop out quick all");
    assert_eq!(lines[n - 4..n - 1], extra);
    assert_eq!(all.lines().count() + 3, n);
    assert!(extra.iter().all(|l| !all.contains(l)));
    assert!(lines[..n - 4].iter().all(|l| all.contains(l)));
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
fn rules_family_matches_address() {
    let text = rules(&Hold::default(), "utun12", None);
    for (addr, len) in local_networks() {
        let family = if addr.is_ipv4() { "inet" } else { "inet6" };
        let line = format!("pass out quick {family} to {addr}/{len} flags any");
        assert!(text.lines().any(|l| l == line), "{line}");
    }
    assert!(text
        .lines()
        .any(|l| l == "pass out quick inet to 10.0.0.0/8 flags any"));
    assert!(text
        .lines()
        .any(|l| l == "pass out quick inet6 to fe80::/10 flags any"));
}

fn names(fake: &Fake) -> Vec<String> {
    fake.log
        .borrow()
        .iter()
        .map(|c| c.lines().next().unwrap_or("").to_string())
        .collect()
}

#[path = "wall_tests_dns.rs"]
mod dns;
#[path = "wall_tests_pf.rs"]
mod pf;
#[path = "wall_tests_token.rs"]
mod token;
#[path = "wall_tests_tun.rs"]
mod tun;
#[path = "wall_tests_watch.rs"]
mod watch;
