use super::*;
use crate::transport::net::idle::IdleSwitch;
use crate::transport::net_hyper::conn::idle::SessionIdle;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::time::Instant;

/// Accepts every write into `written`; `flush` never completes.
struct NeverFlushes {
    written: Vec<u8>,
}

impl AsyncWrite for NeverFlushes {
    fn poll_write(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.written.extend_from_slice(buf);
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Pending
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

/// Never accepts a write.
struct StuckWrite;

impl AsyncWrite for StuckWrite {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, _: &[u8]) -> Poll<io::Result<usize>> {
        Poll::Pending
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Pending
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Pending
    }
}

#[tokio::test]
async fn write_one_does_not_wait_for_flush() {
    let mut w = NeverFlushes {
        written: Vec::new(),
    };
    let done = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        write_one(&mut w, &Ctrl::Ping),
    )
    .await;
    assert!(done.expect("write_one waited for flush").is_ok());
    assert!(!w.written.is_empty());
}

#[tokio::test(start_paused = true)]
async fn write_one_still_times_out_on_a_stuck_write() {
    let started = Instant::now();
    let err = write_one(&mut StuckWrite, &Ctrl::Ping).await.unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
    assert!(started.elapsed() >= DEAD_AFTER);
}

#[tokio::test(start_paused = true)]
async fn a_shutdown_that_does_not_end_is_dropped_at_the_limit() {
    let started = Instant::now();
    end_stream(&mut StuckWrite).await;
    assert!(started.elapsed() >= DEAD_AFTER);
    assert!(started.elapsed() < DEAD_AFTER * 2);
}

#[tokio::test]
async fn the_close_frame_reaches_a_live_peer_before_the_stream_ends() {
    let (mut mine, mut theirs) = tokio::io::duplex(1024);
    let close = Ctrl::Close {
        code: 7,
        reason: b"bye".to_vec(),
    };
    assert!(write_one(&mut mine, &close).await.is_ok());
    end_stream(&mut mine).await;
    match read_ctrl(&mut theirs).await.unwrap() {
        Ctrl::Close { code, reason } => {
            assert_eq!(code, 7);
            assert_eq!(&reason[..], b"bye");
        }
        other => panic!("expected Close, got {other:?}"),
    }
    assert!(
        read_ctrl(&mut theirs).await.is_err(),
        "the stream must end after Close"
    );
}

/// A stream that takes writes, never has data to read and never finishes its `shutdown`.
struct HangsOnShutdown;

impl tokio::io::AsyncRead for HangsOnShutdown {
    fn poll_read(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: &mut tokio::io::ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Poll::Pending
    }
}

impl AsyncWrite for HangsOnShutdown {
    fn poll_write(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Pending
    }
}

pub(super) struct NoDial;

impl crate::transport::net_hyper::conn::StreamDialer for NoDial {
    fn dial(
        &self,
        _to: crate::transport::net::id::PeerId,
    ) -> crate::transport::net::stream::BoxFuture<
        '_,
        crate::transport::net::error::NetResult<Box<dyn Duplex>>,
    > {
        Box::pin(async { Err(crate::transport::net::error::NetError::NoRoute) })
    }
}

fn state(out: mpsc::UnboundedSender<Ctrl>) -> Arc<HyperSessionState> {
    state_with(out, &IdleSwitch::new())
}

pub(super) fn state_with(
    out: mpsc::UnboundedSender<Ctrl>,
    switch: &IdleSwitch,
) -> Arc<HyperSessionState> {
    let table = Arc::new(crate::transport::net_hyper::table::Sessions::new());
    state_in(out, switch, table, 1)
}

/// A session with the node `peer_byte` in the given table.
pub(super) fn state_in(
    out: mpsc::UnboundedSender<Ctrl>,
    switch: &IdleSwitch,
    table: Arc<crate::transport::net_hyper::table::Sessions>,
    peer_byte: u8,
) -> Arc<HyperSessionState> {
    state_for(out, switch, table, peer_byte, b"test")
}

/// As `state_in`, for a session of the given service.
pub(super) fn state_for(
    out: mpsc::UnboundedSender<Ctrl>,
    switch: &IdleSwitch,
    table: Arc<crate::transport::net_hyper::table::Sessions>,
    peer_byte: u8,
    service_name: &[u8],
) -> Arc<HyperSessionState> {
    let peer = crate::transport::net::id::NodeSecret::from_bytes(&[peer_byte; 32]).peer_id();
    let idle = SessionIdle::new(switch, &table, peer, service_name);
    Arc::new(HyperSessionState {
        peer,
        session: 1,
        numbered_by_us: true,
        dialer: Arc::new(NoDial),
        table,
        meter: Arc::new(crate::transport::net_hyper::link::LinkMeter::new()),
        out,
        pong_queued: Default::default(),
        close: std::sync::OnceLock::new(),
        closed_tx: tokio::sync::watch::channel(false).0,
        idle,
    })
}

#[tokio::test(start_paused = true)]
async fn write_loop_ends_when_the_shutdown_hangs() {
    let (out, out_rx) = mpsc::unbounded_channel();
    let core = state(out);
    let stream: CtrlStream = Box::new(HangsOnShutdown);
    let (_r, w) = tokio::io::split(stream);
    assert!(core.send(Ctrl::Close {
        code: 0,
        reason: Vec::new()
    }));
    let started = Instant::now();
    let done = timeout(DEAD_AFTER * 2, write_loop(core, w, out_rx)).await;
    assert!(done.is_ok(), "write_loop did not end");
    assert!(started.elapsed() >= DEAD_AFTER);
    assert!(started.elapsed() < DEAD_AFTER * 2);
}
