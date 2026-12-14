//! Tests of the path to a site: one deadline for the lookup and the connections.

use std::time::{Duration, Instant};

use super::super::gate::MAX_LOOKUPS;
use super::*;

/// The path with a place taken from the gate and the length of the deadline given.
async fn reach_within(
    io: &SiteIo,
    name: &str,
    port: u16,
    total: Duration,
) -> Result<TcpStream, SiteState> {
    let place = io.gate.take().await;
    reach_in_place(io, name, port, total, place).await
}

fn io(lookup_delay: Duration, connect_hangs: bool) -> SiteIo {
    SiteIo {
        allowed: Arc::new(|_| true),
        lookup: Arc::new(move |_| {
            Box::pin(async move {
                tokio::time::sleep(lookup_delay).await;
                Ok(vec!["10.20.30.40".parse().unwrap()])
            })
        }),
        connect: Arc::new(move |_| {
            Box::pin(async move {
                if connect_hangs {
                    std::future::pending::<()>().await;
                }
                Err(io::Error::from(io::ErrorKind::ConnectionRefused))
            })
        }),
        gate: LookupGate::new(MAX_LOOKUPS),
    }
}

#[test]
fn the_deadline_is_8_seconds() {
    assert_eq!(SITE_DEADLINE, Duration::from_secs(8));
}

#[tokio::test]
async fn a_silent_lookup_ends_at_the_deadline() {
    let silent = SiteIo {
        lookup: Arc::new(|_| Box::pin(std::future::pending())),
        ..io(Duration::ZERO, false)
    };
    let start = Instant::now();
    let work = reach_within(&silent, "stand", 80, Duration::from_millis(300));
    let found = tokio::time::timeout(Duration::from_secs(5), work).await;
    assert!(matches!(found, Ok(Err(SiteState::NoAnswer))));
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn the_lookup_spends_the_deadline_of_the_connection() {
    // given: a lookup that takes 600 ms, a connection that never ends, a deadline of 1200 ms
    let slow = io(Duration::from_millis(600), true);
    let start = Instant::now();
    // when: the site is reached
    let work = reach_within(&slow, "stand", 80, Duration::from_millis(1200));
    let found = tokio::time::timeout(Duration::from_secs(5), work).await;
    // then: the whole path ends near 1200 ms, not near 1800 ms
    assert!(matches!(found, Ok(Err(SiteState::NoAnswer))));
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(1150), "{took:?}");
    assert!(took < Duration::from_millis(1600), "{took:?}");
}

#[tokio::test]
async fn a_failed_connection_is_no_answer() {
    let refused = io(Duration::ZERO, false);
    let found = reach_within(&refused, "stand", 80, Duration::from_secs(5)).await;
    assert!(matches!(found, Err(SiteState::NoAnswer)));
}

#[tokio::test(start_paused = true)]
async fn a_silent_first_address_leaves_time_for_the_second() {
    // given: two open addresses; the first never answers, the second refuses at once
    let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = asked.clone();
    let two = SiteIo {
        lookup: Arc::new(|_| {
            Box::pin(async {
                Ok(vec![
                    "10.20.30.40".parse().unwrap(),
                    "10.20.30.42".parse().unwrap(),
                ])
            })
        }),
        connect: Arc::new(move |addr| {
            log.lock().unwrap().push(addr.ip().to_string());
            let first = addr.ip().to_string() == "10.20.30.40";
            Box::pin(async move {
                if first {
                    std::future::pending::<()>().await;
                }
                Err(io::Error::from(io::ErrorKind::ConnectionRefused))
            })
        }),
        ..io(Duration::ZERO, false)
    };
    // when: the site is reached; the attempt timer is the tokio clock, which is paused and auto-advances
    let began = tokio::time::Instant::now();
    let row = || Some(("stand".to_string(), 80));
    let (_, _, found) = reach_next_row(&two, row).await.unwrap();
    // then: both addresses were tried in order, after one attempt of 3 s, well before the 8 s deadline
    assert!(matches!(found, Err(SiteState::NoAnswer)));
    assert_eq!(*asked.lock().unwrap(), ["10.20.30.40", "10.20.30.42"]);
    let took = began.elapsed();
    let (from, to) = (Duration::from_secs(3), Duration::from_secs(4));
    assert!(took >= from && took < to, "{took:?}");
}

#[tokio::test]
async fn the_normal_connection_opens_without_nagle() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let tcp = (SiteIo::normal().connect)(addr).await.unwrap();
    assert!(tcp.nodelay().unwrap());
}

#[tokio::test]
async fn the_normal_lookup_finds_localhost() {
    let ips = (SiteIo::normal().lookup)("localhost".to_string())
        .await
        .expect("localhost resolves");
    assert!(ips.iter().any(|ip| ip.is_loopback()), "{ips:?}");
}

fn one_place(lookup: Lookup) -> SiteIo {
    SiteIo {
        lookup,
        gate: LookupGate::new(1),
        ..io(Duration::ZERO, false)
    }
}

#[tokio::test]
async fn a_late_lookup_holds_its_place_until_it_ends() {
    // given: one place and a lookup that waits until it is told to end
    let end = Arc::new(tokio::sync::Notify::new());
    let wait = end.clone();
    let slow = one_place(Arc::new(move |_| {
        let wait = wait.clone();
        Box::pin(async move {
            wait.notified().await;
            Ok(vec!["10.20.30.40".parse().unwrap()])
        })
    }));
    // when: the deadline ends first
    let found = reach_within(&slow, "stand", 80, Duration::from_millis(100)).await;
    // then: the guest has the answer "no answer", but the place stays taken
    assert!(matches!(found, Err(SiteState::NoAnswer)));
    assert!(slow.gate.try_take().is_none());
    assert!(reach_site_if_free(&slow, "stand", 80).await.is_none());
    // and: the place is free when the lookup ends
    end.notify_one();
    let until = Instant::now() + Duration::from_secs(5);
    while slow.gate.try_take().is_none() {
        assert!(Instant::now() < until, "the place is not freed");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn open_connections_do_not_hold_a_lookup_place() {
    // given: one place and a lookup that answers at once with a listener that accepts
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let io = SiteIo {
        connect: Arc::new(move |_| Box::pin(TcpStream::connect(addr))),
        ..one_place(Arc::new(|_| {
            Box::pin(async { Ok(vec!["10.20.30.40".parse().unwrap()]) })
        }))
    };
    // when: two connections are open at one time
    let first = reach_site_if_free(&io, "stand", 80).await.unwrap().unwrap();
    let second = reach_site_if_free(&io, "stand", 80).await.unwrap().unwrap();
    // then: the place is free while both are open
    assert!(io.gate.try_take().is_some());
    drop((first, second));
}
