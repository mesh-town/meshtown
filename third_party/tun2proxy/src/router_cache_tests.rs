use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Counting(AtomicUsize);

impl SessionRouter for Counting {
    fn credentials(&self, _src: SocketAddr, _proto: Proto) -> Option<UserKey> {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        Some(UserKey::new("user", format!("pw{}", n % 1)))
    }
}

struct Setup {
    inner: Arc<Counting>,
    cache: CachedRouter,
    offset: Arc<Mutex<Duration>>,
}

fn setup() -> Setup {
    let inner = Arc::new(Counting(AtomicUsize::new(0)));
    let base = Instant::now();
    let offset = Arc::new(Mutex::new(Duration::ZERO));
    let o = offset.clone();
    let clock: Clock = Box::new(move || base + *o.lock().unwrap());
    let cache = CachedRouter::with_clock(inner.clone(), clock);
    Setup { inner, cache, offset }
}

fn addr(port: u16) -> SocketAddr {
    SocketAddr::from(([10, 0, 0, 2], port))
}

fn calls(s: &Setup) -> usize {
    s.inner.0.load(Ordering::SeqCst)
}

#[test]
fn same_socket_asks_once_within_ttl() {
    let s = setup();
    let a = s.cache.credentials(addr(5000), Proto::Udp);
    *s.offset.lock().unwrap() = Duration::from_secs(1);
    let b = s.cache.credentials(addr(5000), Proto::Udp);
    assert_eq!(calls(&s), 1);
    assert_eq!(a.map(|k| k.username), b.map(|k| k.username));
}

#[test]
fn asks_again_after_ttl() {
    let s = setup();
    s.cache.credentials(addr(5000), Proto::Udp);
    *s.offset.lock().unwrap() = Duration::from_millis(2100);
    s.cache.credentials(addr(5000), Proto::Udp);
    assert_eq!(calls(&s), 2);
}

#[test]
fn proto_and_source_are_separate_keys() {
    let s = setup();
    s.cache.credentials(addr(5000), Proto::Udp);
    s.cache.credentials(addr(5001), Proto::Udp);
    s.cache.credentials(addr(5000), Proto::Tcp);
    assert_eq!(calls(&s), 3);
}

#[test]
fn table_stays_bounded() {
    let s = setup();
    for i in 0..5000u32 {
        let src = SocketAddr::from(([10, 0, (i >> 8) as u8, i as u8], 4000));
        s.cache.credentials(src, Proto::Udp);
        assert!(s.cache.len() <= MAX_ENTRIES + 1);
    }
}
