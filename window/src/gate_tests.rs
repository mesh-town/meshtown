use std::cell::{Cell, RefCell};

use super::*;

const HOME: &str = "http://127.0.0.1:7777/?w=1";

fn origin() -> Origin {
    Origin::parse(HOME).unwrap()
}

fn at(section: &str) -> String {
    format!("{HOME}#{section}")
}

/// `url` without the random part of its mark: `w=1-<16 digits>` gives `w=1`.
fn without_random(url: &str) -> String {
    let (front, mark) = url.split_once("w=").expect("a mark");
    let (number, rest) = mark.split_once('-').expect("a random part");
    assert!(rest[..16].bytes().all(|b| b.is_ascii_hexdigit()), "{url}");
    format!("{front}w={number}{}", &rest[16..])
}

/// The address of a load that `proven` asks for.
fn loaded(step: Option<Step>) -> String {
    match step {
        Some(Step::Load(url)) => url,
        other => panic!("not a load: {other:?}"),
    }
}

#[test]
fn a_permit_lets_one_load_pass() {
    let mut gate = Gate::default();
    let url = gate.load("http://127.0.0.1:7777/");
    assert!(gate.decide(None, &url));
    assert!(!gate.decide(None, &url));
}

#[test]
fn the_permit_counts_before_the_current_address() {
    let mut gate = Gate::default();
    let url = gate.load("http://127.0.0.1:7777/");
    // Linux gives the new address as the current one during a load.
    assert!(gate.decide(Some(&url), &url));
}

#[test]
fn reload_without_a_permit_is_held() {
    let mut gate = Gate::default();
    assert!(!gate.decide(Some(HOME), HOME));
    assert_eq!(gate.proven(Some(HOME)), Some(Step::Reload));
    assert!(gate.decide(Some(HOME), HOME), "the reload has a permit");
}

#[test]
fn section_change_passes() {
    let mut gate = Gate::default();
    assert!(gate.decide(Some(HOME), &at("a")));
    assert!(gate.decide(Some(&at("a")), &at("b")));
    assert_eq!(gate.proven(Some(&at("b"))), None, "nothing is held");
}

#[test]
fn empty_section_is_a_load() {
    let mut gate = Gate::default();
    assert!(!gate.decide(Some(&at("a")), HOME));
    assert!(!gate.decide(Some(&at("a")), &at("")));
    assert!(!gate.decide(Some(&at("a")), &at("a")), "the same section");
}

#[test]
fn other_path_or_query_is_held() {
    let mut gate = Gate::default();
    for url in [
        "http://127.0.0.1:7777/x?w=1#a",
        "http://127.0.0.1:7777/?w=2#a",
        "http://127.0.0.1:7777/?w=1&x=1#a",
    ] {
        assert!(!gate.decide(Some(HOME), url), "{url}");
    }
}

#[test]
fn unknown_current_address_is_a_load() {
    let mut gate = Gate::default();
    assert!(!gate.decide(None, &at("a")));
    assert!(!gate.decide(Some(""), &at("a")));
}

#[test]
fn proven_runs_the_last_held_load_once() {
    let mut gate = Gate::default();
    assert!(!gate.decide(Some(HOME), "http://127.0.0.1:7777/a"));
    assert!(!gate.decide(Some(HOME), "http://127.0.0.1:7777/b#s"));
    let url = loaded(gate.proven(Some(HOME)));
    assert_eq!(without_random(&url), "http://127.0.0.1:7777/b?w=1#s");
    assert_eq!(gate.proven(Some(HOME)), None);
    assert!(gate.decide(Some(HOME), &url), "the load has a permit");
}

#[test]
fn proven_without_a_held_load_does_nothing() {
    assert_eq!(Gate::default().proven(Some(HOME)), None);
}

#[test]
fn a_command_drops_the_held_load() {
    let mut gate = Gate::default();
    assert!(!gate.decide(Some(HOME), HOME));
    gate.load("http://127.0.0.1:7777/");
    assert_eq!(gate.proven(Some(HOME)), None);
}

#[test]
fn a_permit_for_another_address_stays() {
    let mut gate = Gate::default();
    let url = gate.load("http://127.0.0.1:7777/");
    assert!(!gate.decide(None, "http://127.0.0.1:7777/x"));
    assert!(gate.decide(None, &url));
}

#[test]
fn a_failed_load_drops_the_permit() {
    let mut gate = Gate::default();
    let url = gate.load("http://127.0.0.1:7777/");
    gate.failed();
    assert!(!gate.decide(None, &url));
}

#[test]
fn a_held_reload_stays_a_reload_after_a_section_change() {
    let mut gate = Gate::default();
    assert!(!gate.decide(Some(&at("a")), &at("a")));
    assert!(gate.decide(Some(&at("a")), &at("b")));
    assert_eq!(gate.proven(Some(&at("b"))), Some(Step::Reload));
    assert!(gate.decide(Some(&at("b")), &at("b")));
}

#[test]
fn back_loads_the_earlier_address_when_it_is_already_current() {
    let mut gate = Gate::default();
    let first = gate.load("http://127.0.0.1:7777/");
    let second = gate.load("http://127.0.0.1:7777/");
    assert!(gate.decide(None, &second));
    // macOS gives the target of "Back" as the current address, then the earlier one again.
    assert!(!gate.decide(Some(&first), &first));
    let third = loaded(gate.proven(Some(&second)));
    assert_eq!(without_random(&third), "http://127.0.0.1:7777/?w=3");
}

#[test]
fn a_reload_without_a_current_address_does_nothing() {
    for current in [None, Some("")] {
        let mut gate = Gate::default();
        assert!(!gate.decide(Some(HOME), HOME));
        assert_eq!(gate.proven(current), None, "{current:?}");
        assert!(!gate.decide(Some(HOME), HOME), "no permit");
    }
}

#[test]
fn every_load_has_its_own_address() {
    let mut gate = Gate::default();
    let link = "http://127.0.0.1:7777/?token=T#peers";
    let first = gate.load(link);
    assert_eq!(
        without_random(&first),
        "http://127.0.0.1:7777/?token=T&w=1#peers"
    );
    // The page keeps the parameters that are not its own, the number too.
    assert_eq!(
        without_random(&gate.load(&first)),
        "http://127.0.0.1:7777/?token=T&w=2#peers"
    );
    assert_eq!(
        without_random(&gate.load("http://127.0.0.1:7777")),
        "http://127.0.0.1:7777/?w=3"
    );
}

#[test]
fn an_address_does_not_follow_from_another_one() {
    let mut seen = std::collections::HashSet::new();
    for window in 1..=2 {
        let mut gate = Gate::default();
        for load in 1..=3 {
            let url = gate.load("http://127.0.0.1:7777/");
            let random = url.rsplit_once('-').unwrap().1.to_string();
            assert!(seen.insert(random), "window {window}, load {load}: {url}");
        }
    }
}

#[test]
fn open_of_the_bare_address_over_a_section_loads() {
    let mut gate = Gate::default();
    let first = gate.load("http://127.0.0.1:7777/#home");
    let second = gate.load("http://127.0.0.1:7777/");
    assert!(!is_section_change(&first, &second));
    assert!(gate.decide(Some(&first), &second));
    assert!(!gate.decide(Some(&second), &first), "back is a load");
}

/// The lines for the tray and the links for the browser of one navigation.
fn go(gate: &RefCell<Gate>, current: &str, url: &str) -> (bool, String, Vec<String>) {
    let (mut out, mut links) = (Vec::new(), Vec::new());
    let current = Some(current.to_string());
    let pass = navigate(gate, origin(), current, url, &mut out, |u| {
        links.push(u.to_string())
    });
    (pass, String::from_utf8(out).unwrap(), links)
}

#[test]
fn a_held_navigation_writes_check() {
    let gate = RefCell::default();
    assert_eq!(go(&gate, HOME, HOME), (false, "check\n".into(), vec![]));
    assert_eq!(go(&gate, HOME, &at("a")), (true, String::new(), vec![]));
    let foreign = "https://example.org/";
    let want = (false, String::new(), vec![foreign.to_string()]);
    assert_eq!(go(&gate, HOME, foreign), want);
}

#[test]
fn the_current_address_reaches_the_decision() {
    let gate = RefCell::default();
    assert!(go(&gate, &at("a"), &at("b")).0);
    assert!(!go(&gate, "", &at("b")).0);
}

/// A web view that asks for the decision inside a load, as a real one can.
struct FakePage<'a> {
    gate: &'a RefCell<Gate>,
    url: RefCell<String>,
    works: Cell<bool>,
    calls: RefCell<Vec<String>>,
}

impl<'a> FakePage<'a> {
    fn new(gate: &'a RefCell<Gate>) -> Self {
        FakePage {
            gate,
            url: RefCell::new(String::new()),
            works: Cell::new(true),
            calls: RefCell::default(),
        }
    }

    fn take(&self, call: &str, url: &str) -> bool {
        if !self.works.get() {
            return false;
        }
        let pass = go(self.gate, &self.url.borrow(), url).0;
        self.calls.borrow_mut().push(format!("{call} {pass}"));
        *self.url.borrow_mut() = url.to_string();
        true
    }
}

impl Page for FakePage<'_> {
    fn url(&self) -> Option<String> {
        Some(self.url.borrow().clone())
    }

    fn load_url(&self, url: &str) -> bool {
        self.take(&format!("load {url}"), url)
    }

    fn reload(&self) -> bool {
        let url = self.url.borrow().clone();
        self.take("reload", &url)
    }
}

fn send(gate: &RefCell<Gate>, page: &FakePage, cmd: &Command) -> bool {
    run_command(gate, origin(), cmd, page)
}

#[test]
fn a_command_loads_with_a_permit_and_proven_resumes() {
    let gate = RefCell::default();
    let page = FakePage::new(&gate);
    let open = Command::Open("http://127.0.0.1:7777/".to_string());
    assert!(send(&gate, &page, &open));
    let load = Command::Load("http://127.0.0.1:7777/#a".to_string());
    assert!(!send(&gate, &page, &load));
    let second = page.url.borrow().clone();
    assert!(!go(&gate, &second, &second).0, "reload");
    assert!(!send(&gate, &page, &Command::Proven));
    assert!(!go(&gate, &second, HOME).0, "back");
    assert!(!send(&gate, &page, &Command::Proven));
    assert!(send(&gate, &page, &Command::Show));
    let want = [
        "load http://127.0.0.1:7777/?w=1 true",
        "load http://127.0.0.1:7777/?w=2#a true",
        "reload true",
        "load http://127.0.0.1:7777/?w=3 true",
    ];
    let calls = page.calls.borrow();
    let got = calls.iter().map(|call| match call.starts_with("load") {
        true => without_random(call),
        false => call.clone(),
    });
    assert_eq!(got.collect::<Vec<_>>(), want);
}

#[test]
fn a_foreign_command_loads_nothing_and_does_not_show() {
    let gate = RefCell::default();
    let page = FakePage::new(&gate);
    let open = Command::Open("http://127.0.0.1:7778/".to_string());
    assert!(!send(&gate, &page, &open));
    assert!(page.calls.borrow().is_empty());
}

#[test]
fn an_error_of_the_web_view_drops_the_permit() {
    let gate = RefCell::default();
    let page = FakePage::new(&gate);
    page.works.set(false);
    let open = Command::Open("http://127.0.0.1:7777/".to_string());
    send(&gate, &page, &open);
    assert!(!go(&gate, "", HOME).0, "the permit of the load");
    assert!(!go(&gate, HOME, HOME).0);
    *page.url.borrow_mut() = HOME.to_string();
    send(&gate, &page, &Command::Proven);
    assert!(!go(&gate, HOME, HOME).0, "the permit of the reload");
}

/// A pipe that the tray closed.
struct Closed;

impl std::io::Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }
}

#[test]
fn a_closed_output_is_not_an_error() {
    let gate = RefCell::default();
    let current = Some(HOME.to_string());
    let pass = navigate(&gate, origin(), current, HOME, &mut Closed, |_| {});
    assert!(!pass);
}

#[test]
fn foreign_new_window_goes_to_the_browser() {
    let (gate, mut out, mut links) = (RefCell::default(), Vec::new(), Vec::new());
    let url = "https://example.org/";
    new_window(&gate, origin(), url, &mut out, |u| {
        links.push(u.to_string())
    });
    assert_eq!((out, links), (Vec::new(), vec![url.to_string()]));
}
