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

fn at(s: &Setup, millis: u64) {
    *s.offset.lock().unwrap() = Duration::from_millis(millis);
}

fn numbered(i: u32) -> SocketAddr {
    SocketAddr::from(([10, 1, (i >> 8) as u8, i as u8], 4000))
}

#[test]
fn stale_entries_go_first_when_full() {
    let s = setup();
    for i in 0..4095 {
        s.cache.credentials(numbered(i), Proto::Udp);
    }
    at(&s, 1000);
    s.cache.credentials(addr(7000), Proto::Udp);
    at(&s, 2500);
    s.cache.credentials(numbered(5000), Proto::Udp);
    let before = calls(&s);
    s.cache.credentials(addr(7000), Proto::Udp);
    assert_eq!(calls(&s), before);
    assert_eq!(s.cache.len(), 2);
}

struct Slow {
    offset: Arc<Mutex<Duration>>,
    calls: AtomicUsize,
}

impl SessionRouter for Slow {
    fn credentials(&self, _src: SocketAddr, _proto: Proto) -> Option<UserKey> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        *self.offset.lock().unwrap() += Duration::from_millis(1500);
        None
    }
}

#[test]
fn slow_lookup_does_not_extend_entry() {
    let base = Instant::now();
    let offset = Arc::new(Mutex::new(Duration::ZERO));
    let inner = Arc::new(Slow {
        offset: offset.clone(),
        calls: AtomicUsize::new(0),
    });
    let o = offset.clone();
    let cache = CachedRouter::with_clock(inner.clone(), Box::new(move || base + *o.lock().unwrap()));
    cache.credentials(addr(5000), Proto::Udp);
    *offset.lock().unwrap() = Duration::from_millis(2100);
    cache.credentials(addr(5000), Proto::Udp);
    assert_eq!(inner.calls.load(Ordering::SeqCst), 2);
}

#[test]
fn tcp_asks_every_time() {
    let s = setup();
    s.cache.credentials(addr(5000), Proto::Tcp);
    at(&s, 1000);
    s.cache.credentials(addr(5000), Proto::Tcp);
    assert_eq!(calls(&s), 2);
}

struct SlowCounting(AtomicUsize);

impl SessionRouter for SlowCounting {
    fn credentials(&self, _src: SocketAddr, _proto: Proto) -> Option<UserKey> {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(200));
        Some(UserKey::new("user", format!("pw{n}")))
    }
}

#[test]
fn in_flight_lookups_share_one_call() {
    let inner = Arc::new(SlowCounting(AtomicUsize::new(0)));
    let cache = Arc::new(CachedRouter::new(inner.clone()));
    let threads: Vec<_> = (0..20)
        .map(|_| {
            let cache = cache.clone();
            std::thread::spawn(move || cache.credentials(addr(5000), Proto::Udp))
        })
        .collect();
    let answers: Vec<_> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    assert_eq!(inner.0.load(Ordering::SeqCst), 1, "calls of the router");
    assert!(
        answers.iter().all(|a| a == &answers[0] && a.is_some()),
        "answers differ: {answers:?}"
    );
}
