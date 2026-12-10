use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tun2proxy::{Proto, SessionRouter};

use super::{live, AppList, AppRouter, OwnerLookup};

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
