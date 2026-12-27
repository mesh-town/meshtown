//! The header exchange has a limit: a peer that does not read cannot hold a dial.

use super::*;
use crate::transport::net::id::NodeSecret;
use crate::transport::net_hyper::conn::{establish_dialed_session, StreamDialer};
use crate::transport::net_hyper::table::{SessionKey, Sessions};
use crate::transport::net_hyper::wire::read_header;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tokio::io::duplex;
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

#[tokio::test(start_paused = true)]
async fn session_whose_open_is_not_read_fails_and_is_forgotten() {
    // given
    let peer = NodeSecret::from_bytes(&[5; 32]).peer_id();
    let table = Arc::new(Sessions::new());
    let (near, _far) = duplex(1);
    // when
    let dialer = Arc::new(NoStreams);
    let open = establish_dialed_session(peer, 7, b"svc", Box::new(near), dialer, table.clone());
    let res = timeout(HEADER_LIMIT * 3, open).await;
    // then
    let res = res.expect("the header has a limit");
    assert!(matches!(res, Err(NetError::Timeout)));
    let key = SessionKey {
        peer,
        session: 7,
        numbered_by_us: true,
    };
    assert_eq!(table.reserve(key).err(), Some(REFUSE_NO_SESSION));
}
