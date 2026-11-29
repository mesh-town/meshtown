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
    /// The token file of the data directory: shared by the clones, so a new `Wall` over a clone sees it.
    saved: Rc<RefCell<Option<String>>>,
    /// Whether the filter holds the saved token (false: the token is void or the filter is on for others).
    on: Rc<RefCell<bool>>,
    /// The interfaces the system has, and the devices the hold tunnel was started on.
    ifaces: Rc<RefCell<Vec<String>>>,
    /// Whether listing the interfaces fails.
    unlistable: Rc<RefCell<bool>>,
    tuns: Rc<RefCell<Vec<String>>>,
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
    fn holds(&self, _token: &str) -> bool {
        *self.on.borrow()
    }
    fn interfaces(&self) -> anyhow::Result<Vec<String>> {
        anyhow::ensure!(!*self.unlistable.borrow(), "interfaces cannot be listed");
        Ok(self.ifaces.borrow().clone())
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
    let text = rules(&Hold::default(), "utun12");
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
    let all = rules(&Hold::default(), "utun12");
    let chosen = rules(&selected(), "utun12");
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
    let text = rules(&Hold::default(), "utun12");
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

#[test]
fn pass_rules_take_any_flags() {
    for hold in [Hold::default(), selected()] {
        let text = rules(&hold, "utun12");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.last(), Some(&"block drop out quick all"));
        for line in lines.iter().filter(|l| l.starts_with("pass")) {
            // `pf` takes TCP flags on TCP and on rules without a protocol, not on UDP.
            assert!(
                line.contains("flags any") || line.contains("proto udp"),
                "{line}"
            );
        }
    }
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

#[test]
fn free_utun_skips_taken() {
    let names = |l: &[&str]| l.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert_eq!(free_utun(&names(&["utun3", "lo0"])), "utun10");
    assert_eq!(free_utun(&names(&["utun3", "utun10", "utun11"])), "utun12");
}

#[test]
fn rules_pass_named_tunnel() {
    let text = rules(&selected(), "utun12");
    assert!(text
        .lines()
        .any(|l| l == "pass out quick on utun12 all flags any"));
    assert!(!text.contains("on utun "));
}

#[test]
fn rules_without_apps_have_no_tunnel_pass() {
    let text = rules(&Hold::default(), "utun12");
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
