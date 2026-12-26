//! Reaction scenarios: raw readings go through the real `Tracker`, calls are recorded; time is paused.

use super::tests::{triple, Recorder};
use super::*;
use crate::transport::net_hyper::netchange::source::{Seen, Tracker};
use std::net::{IpAddr, Ipv4Addr};
use tokio::sync::mpsc;
use tokio::time::sleep;

type Reading = (Vec<Seen>, Option<&'static str>, Option<Instant>);

/// A source fed with OS readings; the readings go through a real `Tracker`.
struct Readings {
    rx: mpsc::UnboundedReceiver<Reading>,
    tracker: Tracker,
}

impl Readings {
    async fn event(&mut self) -> Option<NetEvent> {
        loop {
            let (seen, route, woke) = self.rx.recv().await?;
            if let Some(e) = self.tracker.step(&seen, route, woke) {
                return Some(e);
            }
        }
    }
}

impl NetEvents for Readings {
    fn next(&mut self) -> BoxFuture<'_, Option<NetEvent>> {
        Box::pin(self.event())
    }
    fn recheck(&mut self) -> BoxFuture<'_, Option<NetEvent>> {
        Box::pin(async { None })
    }
}

fn ifc(name: &str, last: u8) -> Seen {
    (
        name.to_string(),
        vec![IpAddr::V4(Ipv4Addr::new(192, 168, last, 5))],
    )
}

fn lan() -> Reading {
    (vec![ifc("en0", 1)], Some("en0"), None)
}

fn start() -> (mpsc::UnboundedSender<Reading>, Recorder) {
    let (seen, route, woke) = lan();
    let (tx, rx) = mpsc::unbounded_channel();
    let tracker = Tracker::new(&seen, route, woke, false);
    let rec = Recorder::default();
    let (_stop, stop_rx) = watch::channel(false);
    let events = Box::new(Readings { rx, tracker });
    crate::node::output::spawn(react_loop(events, Arc::new(rec.clone()), stop_rx));
    std::mem::forget(_stop);
    (tx, rec)
}

#[tokio::test(start_paused = true)]
async fn bridge_up_and_down_closes_no_sessions() {
    let (tx, rec) = start();
    tx.send((vec![ifc("en0", 1), ifc("bridge100", 64)], Some("en0"), None))
        .unwrap();
    tx.send(lan()).unwrap();
    sleep(Duration::from_secs(5)).await;
    assert!(rec.calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn route_change_closes_once() {
    let (tx, rec) = start();
    tx.send((vec![ifc("en0", 1), ifc("en1", 2)], Some("en1"), None))
        .unwrap();
    sleep(Duration::from_secs(5)).await;
    assert_eq!(rec.calls(), triple());
}

#[tokio::test(start_paused = true)]
async fn wake_reacts_once() {
    let (tx, rec) = start();
    tx.send((vec![ifc("en0", 1)], Some("en0"), Some(Instant::now())))
        .unwrap();
    sleep(Duration::from_secs(5)).await;
    assert_eq!(rec.calls(), triple());
}
