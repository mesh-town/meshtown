//! Tests for `tcp_accept.rs`: the retry after an accept error.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use super::*;

/// A source that gives the results of a list, then nothing.
struct Listed(Mutex<VecDeque<io::Result<Accepted>>>);

impl Source for Listed {
    async fn accept(&self) -> io::Result<Accepted> {
        let next = self.0.lock().unwrap().pop_front();
        match next {
            Some(result) => result,
            None => std::future::pending().await,
        }
    }
}

static REPORTS: AtomicUsize = AtomicUsize::new(0);

fn count_report(_: &io::Error) {
    REPORTS.fetch_add(1, Ordering::SeqCst);
}

#[tokio::test(start_paused = true)]
async fn next_retries_after_a_pause_and_reports_once() {
    // given: a source with two errors in a row, then a connection
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, server) = tokio::join!(TcpStream::connect(addr), listener.accept());
    let from = client.unwrap().local_addr().unwrap();
    let results = [
        Err(io::Error::other("first")),
        Err(io::Error::other("second")),
        server,
    ];
    let mut acceptor = Acceptor::new(Listed(Mutex::new(results.into())), count_report);

    // when: the next connection is asked for
    let start = tokio::time::Instant::now();
    let (_stream, peer) = acceptor.next().await;

    // then: a pause after each error, one report
    assert_eq!(peer, from);
    assert_eq!(start.elapsed(), Duration::from_secs(2));
    assert_eq!(REPORTS.load(Ordering::SeqCst), 1);
}
