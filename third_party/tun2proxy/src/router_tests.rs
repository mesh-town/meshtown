use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

struct ByPort;

impl SessionRouter for ByPort {
    fn credentials(&self, src: SocketAddr, _proto: Proto) -> Option<UserKey> {
        (src.port() == 1).then(|| UserKey::new("direct", ""))
    }
}

#[test]
fn credentials_follow_the_router() {
    let built = Arc::new(AtomicUsize::new(0));
    let counter = built.clone();
    let set: KeyedSet<String> = KeyedSet::new(move |key| {
        counter.fetch_add(1, Ordering::SeqCst);
        Arc::new(key.map_or("plain".to_string(), |k| k.username))
    });
    let router = ByPort;
    let pick = |port: u16| set.get(router.credentials(([10, 0, 0, 2], port).into(), Proto::Tcp));
    assert_eq!(*pick(1), "direct");
    assert_eq!(*pick(2), "plain");
    assert!(Arc::ptr_eq(&pick(1), &pick(1)), "the same credentials share one value");
    assert!(!Arc::ptr_eq(&pick(1), &pick(2)));
    assert_eq!(built.load(Ordering::SeqCst), 2);
}
