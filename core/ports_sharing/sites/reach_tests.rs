//! Tests of `reach_site`: one deadline for the lookup and the connections.

use std::time::{Duration, Instant};

use super::*;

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
    let work = reach_site_within(&silent, "stand", 80, Duration::from_millis(300));
    let found = tokio::time::timeout(Duration::from_secs(5), work).await;
    assert!(matches!(found, Ok(Err(SiteState::NoAnswer))));
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn the_lookup_spends_the_deadline_of_the_connection() {
    // given: a lookup that takes 300 ms, a connection that never ends, a deadline of 600 ms
    let slow = io(Duration::from_millis(300), true);
    let start = Instant::now();
    // when: the site is reached
    let work = reach_site_within(&slow, "stand", 80, Duration::from_millis(600));
    let found = tokio::time::timeout(Duration::from_secs(5), work).await;
    // then: the whole path ends near 600 ms, not near 900 ms
    assert!(matches!(found, Ok(Err(SiteState::NoAnswer))));
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(550), "{took:?}");
    assert!(took < Duration::from_millis(850), "{took:?}");
}

#[tokio::test]
async fn a_failed_connection_is_no_answer() {
    let refused = io(Duration::ZERO, false);
    let found = reach_site_within(&refused, "stand", 80, Duration::from_secs(5)).await;
    assert!(matches!(found, Err(SiteState::NoAnswer)));
}
