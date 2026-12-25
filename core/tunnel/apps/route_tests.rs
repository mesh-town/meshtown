use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tun2proxy::{Proto, SessionRouter};

use super::{live, AppList, AppRouter, LiveList, Met, OwnerLookup};

/// A fixed table of owners by local port.
struct Owners(Vec<(u16, &'static str)>);

impl OwnerLookup for Owners {
    fn image_of(&self, src: SocketAddr, _proto: Proto) -> Option<String> {
        let found = self.0.iter().find(|(port, _)| *port == src.port());
        found.map(|(_, image)| (*image).to_string())
    }
}

fn router() -> AppRouter<Owners> {
    let owners = Owners(vec![(1000, r"C:\a\chosen.exe"), (2000, r"C:\a\other.exe")]);
    AppRouter::new(live(AppList::parse("chosen.exe\n")), owners)
}

fn src(port: u16) -> SocketAddr {
    ([10, 0, 0, 1], port).into()
}

#[test]
fn unknown_owner_goes_direct() {
    let key = router()
        .credentials(src(3000), Proto::Tcp)
        .expect("a login");
    assert_eq!(key.username, "direct");
    let other = router()
        .credentials(src(2000), Proto::Udp)
        .expect("a login");
    assert_eq!(other.username, "direct");
}

/// An owner table that counts the owner searches.
struct Counting(Arc<AtomicUsize>);

impl OwnerLookup for Counting {
    fn image_of(&self, _src: SocketAddr, _proto: Proto) -> Option<String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        None
    }
}

#[test]
fn empty_list_skips_the_owner_search() {
    let calls = Arc::new(AtomicUsize::new(0));
    let router = AppRouter::new(live(AppList::default()), Counting(calls.clone()));
    assert!(router.credentials(src(1000), Proto::Tcp).is_none());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn chosen_owner_goes_to_the_mesh() {
    assert!(router().credentials(src(1000), Proto::Tcp).is_none());
    let everything = AppRouter::new(live(AppList::default()), Owners(vec![]));
    assert!(everything.credentials(src(3000), Proto::Tcp).is_none());
}

#[test]
fn list_change_applies_to_next_session() {
    let list = live(AppList::parse("chosen.exe\n"));
    let owners = Owners(vec![(1000, r"C:\a\chosen.exe")]);
    let router = AppRouter::new(list.clone(), owners);
    assert!(router.credentials(src(1000), Proto::Tcp).is_none());
    *list.write().unwrap() = AppList::parse("other.exe\n");
    let key = router.credentials(src(1000), Proto::Tcp).expect("a login");
    assert_eq!(key.username, "direct");
}

#[test]
fn poisoned_list_still_routes() {
    let list = live(AppList::parse("chosen.exe\n"));
    let writer = list.clone();
    let died = std::thread::spawn(move || {
        let _guard = writer.write().unwrap();
        panic!("the writer dies");
    })
    .join();
    assert!(died.is_err());
    assert!(list.is_poisoned());
    let owners = Owners(vec![(1000, r"C:\a\chosen.exe"), (2000, r"C:\a\other.exe")]);
    let router = AppRouter::new(list.clone(), owners);
    assert!(router.credentials(src(1000), Proto::Tcp).is_none());
    let other = router.credentials(src(2000), Proto::Tcp).expect("a login");
    assert_eq!(other.username, "direct");
    assert_eq!(super::snapshot(&list), AppList::parse("chosen.exe\n"));
}

type Seen = Arc<std::sync::Mutex<Vec<String>>>;

/// A `Met` that records the paths it gets.
fn recorder() -> (Met, Seen) {
    let seen = Seen::default();
    let sink = seen.clone();
    let met: Met = Arc::new(move |path| {
        sink.lock().unwrap().push(path.to_string());
        true
    });
    (met, seen)
}

fn meeting(list: &str, owners: Vec<(u16, &'static str)>) -> (AppRouter<Owners>, Seen) {
    let (met, seen) = recorder();
    let router = AppRouter::new(live(AppList::parse(list)), Owners(owners)).meeting(met);
    (router, seen)
}

#[test]
fn chosen_owner_is_met_once() {
    let owners = vec![(1000, r"C:\a\chosen.exe"), (2000, r"C:\a\other.exe")];
    let (router, seen) = meeting("chosen.exe\n", owners);
    assert!(router.credentials(src(1000), Proto::Tcp).is_none());
    assert!(router.credentials(src(1000), Proto::Tcp).is_none());
    assert!(router.credentials(src(2000), Proto::Tcp).is_some());
    assert_eq!(*seen.lock().unwrap(), [r"C:\a\chosen.exe"]);
}

#[test]
fn other_and_unknown_owners_are_not_met() {
    let (router, seen) = meeting("chosen.exe\n", vec![(2000, r"C:\a\other.exe")]);
    for port in [2000, 3000] {
        let key = router.credentials(src(port), Proto::Tcp).expect("a login");
        assert_eq!(key.username, "direct");
    }
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn all_apps_list_meets_nobody() {
    let (router, seen) = meeting("", vec![(1000, r"C:\a\chosen.exe")]);
    assert!(router.credentials(src(1000), Proto::Tcp).is_none());
    assert!(seen.lock().unwrap().is_empty());
}

/// An owner table that empties the list during the search.
struct Emptying(LiveList);

impl OwnerLookup for Emptying {
    fn image_of(&self, _src: SocketAddr, _proto: Proto) -> Option<String> {
        *self.0.write().unwrap() = AppList::default();
        Some(r"C:\a\chosen.exe".to_string())
    }
}

#[test]
fn list_emptied_during_search_meets_nobody() {
    let list = live(AppList::parse("chosen.exe\n"));
    let (met, seen) = recorder();
    let router = AppRouter::new(list.clone(), Emptying(list)).meeting(met);
    assert!(router.credentials(src(1000), Proto::Tcp).is_none());
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn two_chosen_programs_are_met_each() {
    let owners = vec![(1000, r"C:\a\chosen.exe"), (2000, r"C:\b\second.exe")];
    let (router, seen) = meeting("chosen.exe\nsecond.exe\n", owners);
    for port in [1000, 2000, 1000, 2000] {
        assert!(router.credentials(src(port), Proto::Tcp).is_none());
    }
    assert_eq!(
        *seen.lock().unwrap(),
        [r"C:\a\chosen.exe", r"C:\b\second.exe"]
    );
}

#[test]
fn met_runs_without_the_list_lock() {
    let list = live(AppList::parse("chosen.exe\n"));
    let results = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (probe, sink) = (list.clone(), results.clone());
    let met: Met = Arc::new(move |_| {
        sink.lock().unwrap().push(probe.try_write().is_ok());
        true
    });
    let owners = Owners(vec![(1000, r"C:\a\chosen.exe")]);
    let router = AppRouter::new(list, owners).meeting(met);
    assert!(router.credentials(src(1000), Proto::Tcp).is_none());
    assert_eq!(*results.lock().unwrap(), [true]);
}

#[test]
fn refused_path_is_offered_again() {
    let answers = Arc::new(std::sync::Mutex::new(vec![true, false]));
    let calls = Arc::new(AtomicUsize::new(0));
    let (replies, count) = (answers.clone(), calls.clone());
    let met: Met = Arc::new(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
        replies.lock().unwrap().pop().unwrap_or(true)
    });
    let owners = Owners(vec![(1000, r"C:\a\chosen.exe")]);
    let router = AppRouter::new(live(AppList::parse("chosen.exe\n")), owners).meeting(met);
    for _ in 0..2 {
        assert!(router.credentials(src(1000), Proto::Tcp).is_none());
    }
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(router.credentials(src(1000), Proto::Tcp).is_none());
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}
