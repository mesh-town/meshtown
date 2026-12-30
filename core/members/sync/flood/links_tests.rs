//! Tests for choosing a link on simultaneous dials: both sides decide the same way.

use super::{keeps_new, Link, Links, Placed};
use crate::transport::net::facade::test_support::pid;
use crate::transport::net::id::PeerId;
use crate::transport::net::stream::{BoxFuture, StreamPair};
use crate::transport::net::transport::PeerConn;
use crate::transport::net::{LinkInfo, NetError, NetResult};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::{advance, Instant};

/// A connection that the link table only closes.
struct Closing;

impl PeerConn for Closing {
    fn peer(&self) -> PeerId {
        pid(2)
    }
    fn stable_id(&self) -> u64 {
        1
    }
    fn open(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        Box::pin(async { Err(NetError::Closed) })
    }
    fn accept(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        Box::pin(async { Err(NetError::Closed) })
    }
    fn link(&self) -> LinkInfo {
        unimplemented!("the link table does not read it")
    }
    fn close(&self, _code: u32, _reason: &[u8]) {}
    fn closed(&self) -> BoxFuture<'_, ()> {
        Box::pin(std::future::pending())
    }
}

fn link(link_no: u64, dialer: PeerId) -> Link {
    Link {
        link_no,
        dialer,
        conn: Arc::new(Closing),
        out: mpsc::channel(1).0,
        heard: Instant::now(),
        held: Default::default(),
    }
}

/// given: a current link dialed by the smaller node → when: the bigger node dials after a silence on it
/// → then: the new link loses before the limit and wins from the limit.
#[tokio::test(start_paused = true)]
async fn a_new_link_replaces_a_silent_one() {
    let (a, b) = (pid(1).min(pid(2)), pid(1).max(pid(2)));
    let limit = Duration::from_secs(30);
    for (silent, replaced) in [(29, false), (30, true)] {
        let mut links = Links::new(a, limit);
        assert!(matches!(links.place(b, link(1, a)), Placed::Up));
        advance(Duration::from_secs(silent)).await;
        let placed = links.place(b, link(2, b));
        assert_eq!(matches!(placed, Placed::Replaced(_)), replaced, "{silent}");
        assert_eq!(links.is_current(b, 2), replaced, "{silent}");
    }
}

mod keeps_new {
    use super::*;

    /// given: two links, one dialed by A (the smaller), the other by B → when: both sides decide which one stays
    /// in any arrival order → then: the decisions match and the smaller one's link stays.
    #[test]
    fn smaller_dialer_wins() {
        let (a, b) = (pid(1).min(pid(2)), pid(1).max(pid(2)));

        // A's link arrived first, B's second: the new one (B) loses on both sides
        assert!(!keeps_new(a, b, a, b));
        assert!(!keeps_new(b, a, a, b));
        // B's link arrived first, A's second: the new one (A) wins on both sides
        assert!(keeps_new(a, b, b, a));
        assert!(keeps_new(b, a, b, a));
    }

    /// given: the current and the new one were dialed by the same side → when: both sides decide → then: the new one wins on both.
    #[test]
    fn same_dialer_new_wins() {
        let (a, b) = (pid(1).min(pid(2)), pid(1).max(pid(2)));

        for dialer in [a, b] {
            assert!(keeps_new(a, b, dialer, dialer));
            assert!(keeps_new(b, a, dialer, dialer));
        }
    }
}
