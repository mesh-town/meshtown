use std::net::SocketAddr;

use tun2proxy::{Proto, SessionRouter};

use super::{AppList, AppRouter, OwnerLookup};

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
    AppRouter::new(AppList::parse("chosen.exe\n"), owners)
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

#[test]
fn chosen_owner_goes_to_the_mesh() {
    assert!(router().credentials(src(1000), Proto::Tcp).is_none());
    let everything = AppRouter::new(AppList::default(), Owners(vec![]));
    assert!(everything.credentials(src(3000), Proto::Tcp).is_none());
}
