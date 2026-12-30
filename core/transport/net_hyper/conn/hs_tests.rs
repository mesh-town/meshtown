//! The header exchange has a limit: a peer that does not read cannot hold a dial.

use super::*;
use crate::transport::net::id::NodeSecret;
use crate::transport::net_hyper::conn::{establish_dialed_session, StreamDialer};
use crate::transport::net_hyper::table::{SessionKey, Sessions};
use crate::transport::net_hyper::wire::{read_header, write_reply};
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tokio::io::{duplex, DuplexStream};
use tokio::time::Instant;
use townjump_dht::Duplex;

/// Takes every byte, and never finishes a flush.
struct StuckFlush;

impl AsyncWrite for StuckFlush {
    fn poll_write(
        self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        Poll::Ready(Ok(data.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Pending
    }

    fn poll_shutdown(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

struct NoStreams;

impl StreamDialer for NoStreams {
    fn dial(
        &self,
        _to: crate::transport::net::id::PeerId,
    ) -> crate::transport::net::stream::BoxFuture<'_, NetResult<Box<dyn Duplex>>> {
        Box::pin(async { Err(NetError::NoRoute) })
    }
}

fn header() -> Header {
    Header::Open {
        session: 7,
        service_name: b"svc".to_vec(),
    }
}

/// Sends the header to `w`: it fails with `Timeout` at `HEADER_LIMIT`.
async fn assert_fails_at_the_limit<W: AsyncWrite + Unpin>(mut w: W) {
    let started = Instant::now();
    let sent = timeout(HEADER_LIMIT * 3, send_header(&mut w, &header())).await;
    let sent = sent.expect("the header has a limit");
    assert!(matches!(sent, Err(NetError::Timeout)), "got {sent:?}");
    assert_eq!(started.elapsed(), HEADER_LIMIT);
}

#[tokio::test(start_paused = true)]
async fn header_that_cannot_be_sent_fails_at_the_limit() {
    let (near, _far) = duplex(1);
    assert_fails_at_the_limit(near).await;
}

#[tokio::test(start_paused = true)]
async fn stuck_flush_fails_at_the_limit() {
    assert_fails_at_the_limit(StuckFlush).await;
}

#[tokio::test]
async fn sent_header_is_read_whole() {
    let (mut near, mut far) = duplex(64);
    send_header(&mut near, &header()).await.expect("send");
    assert_eq!(read_header(&mut far).await.expect("read"), header());
}

fn peer() -> crate::transport::net::id::PeerId {
    NodeSecret::from_bytes(&[5; 32]).peer_id()
}

/// Opens a session over `near` and gives the error of the failed exchange.
async fn open_error(near: DuplexStream, table: Arc<Sessions>) -> NetError {
    let dialer = Arc::new(NoStreams);
    let open = establish_dialed_session(peer(), 7, b"svc", Box::new(near), dialer, table);
    let res = timeout(HEADER_LIMIT * 3, open).await;
    res.expect("the exchange has a limit")
        .err()
        .expect("the open fails")
}

/// The error of a session whose far end reads the header and then does `then`.
async fn error_after_header<F: std::future::Future<Output = ()>>(
    then: impl FnOnce(DuplexStream) -> F,
) -> NetError {
    let (near, mut far) = duplex(64);
    let member = async {
        read_header(&mut far).await.expect("read");
        then(far).await;
    };
    tokio::join!(open_error(near, Arc::new(Sessions::new())), member).0
}

#[tokio::test(start_paused = true)]
async fn session_whose_open_is_not_read_fails_and_is_forgotten() {
    // given
    let table = Arc::new(Sessions::new());
    let (near, _far) = duplex(1);
    // when
    let error = open_error(near, table.clone()).await;
    // then
    assert!(matches!(error, NetError::NoPath { .. }), "got {error:?}");
    assert!(error.member_answered());
    assert_eq!(error.to_string(), "timed out");
    let key = SessionKey {
        peer: peer(),
        session: 7,
        numbered_by_us: true,
    };
    assert_eq!(table.reserve(key).err(), Some(REFUSE_NO_SESSION));
}

#[tokio::test(start_paused = true)]
async fn no_ack_says_that_the_member_answered() {
    let started = Instant::now();
    let error = error_after_header(|far| async move {
        tokio::time::sleep(HEADER_LIMIT * 2).await;
        drop(far);
    })
    .await;
    assert!(error.member_answered(), "got {error:?}");
    assert_eq!(error.to_string(), "timed out");
    assert_eq!(started.elapsed(), HEADER_LIMIT * 2);
}

#[tokio::test]
async fn a_stream_cut_before_the_ack_says_that_the_member_answered() {
    let error = error_after_header(|far| async move { drop(far) }).await;
    assert!(error.member_answered(), "got {error:?}");
    assert!(error.to_string().starts_with("I/O error: "), "got {error}");
}

type Expected = fn(&NetError) -> bool;

#[tokio::test]
async fn a_refusal_does_not_say_that_the_member_answered() {
    let cases: [(u32, Expected); 3] = [
        (REFUSE_UNSERVED, |e| matches!(e, NetError::Refused)),
        (REFUSE_NO_SESSION, |e| matches!(e, NetError::Closed)),
        (u32::MAX, |e| matches!(e, NetError::Other(_))),
    ];
    for (code, expected) in cases {
        let error = error_after_header(|mut far| async move {
            let reason = Vec::new();
            let reply = Reply::Refuse { code, reason };
            write_reply(&mut far, &reply).await.expect("reply");
        })
        .await;
        assert!(expected(&error), "{code}: {error:?}");
        assert!(!error.member_answered(), "{code}");
    }
}
