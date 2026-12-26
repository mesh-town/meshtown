//! The link writer: `Ping` on its own timer, or on the common beat in idle mode.

use super::*;
use crate::transport::net::error::NetResult;
use crate::transport::net::id::NodeSecret;
use crate::transport::net::idle::{IdleWatch, LinkMode};
use crate::transport::net::link::LinkInfo;
use crate::transport::net::stream::BoxFuture;
use tokio::io::DuplexStream;
use tokio::sync::watch;
use tokio::time::{sleep, timeout_at, Instant};

const fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// Connections that only answer what the link tasks ask: `Plain` keeps the default `idle_watch`.
struct Plain;
struct Switched(IdleWatch);

macro_rules! stub_conn {
    ($name:ty $(, $extra:item)?) => {
        impl PeerConn for $name {
            fn peer(&self) -> PeerId {
                NodeSecret::from_bytes(&[4; 32]).peer_id()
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
                unimplemented!("not used by the link tasks")
            }
            fn close(&self, _code: u32, _reason: &[u8]) {}
            fn closed(&self) -> BoxFuture<'_, ()> {
                Box::pin(std::future::pending())
            }
            $($extra)?
        }
    };
}

stub_conn!(Plain);
stub_conn!(
    Switched,
    fn idle_watch(&self) -> IdleWatch {
        self.0.clone()
    }
);

/// A started link: what it writes arrives at `wire`.
struct Link {
    out: mpsc::Sender<Frame>,
    wire: BoxRecv,
    _tasks: JoinSet<()>,
    _keep: (DuplexStream, mpsc::Receiver<TopicCmd>),
}

fn start(conn: Arc<dyn PeerConn>) -> Link {
    let (send, far_recv) = tokio::io::duplex(4096);
    let (far_send, recv) = tokio::io::duplex(4096);
    let (cmd, cmd_rx) = mpsc::channel(8);
    let t = Tuning {
        dead_after: secs(3600),
        ..Tuning::default()
    };
    let mut tasks = JoinSet::new();
    let pair = StreamPair {
        send: Box::new(send),
        recv: Box::new(recv),
    };
    let out = spawn_link(&mut tasks, conn.peer(), 1, conn, pair, cmd, &t);
    Link {
        out,
        wire: Box::new(far_recv),
        _tasks: tasks,
        _keep: (far_send, cmd_rx),
    }
}

/// The frames that arrive before `end`.
async fn frames_until(link: &mut Link, end: Instant) -> Vec<Frame> {
    let mut seen = Vec::new();
    while let Ok(frame) = timeout_at(end, read_frame(&mut link.wire)).await {
        seen.push(frame.expect("a whole frame"));
    }
    seen
}

fn pings(frames: &[Frame]) -> usize {
    let n = frames.iter().filter(|f| matches!(f, Frame::Ping)).count();
    assert_eq!(n, frames.len(), "only Ping was expected: {frames:?}");
    n
}

fn idle_conn() -> (watch::Sender<LinkMode>, watch::Sender<u64>, Arc<Switched>) {
    let mode = watch::Sender::new(LinkMode::IdleHere { peer_aware: false });
    let beat = watch::Sender::new(0);
    let conn = Arc::new(Switched(IdleWatch {
        mode: mode.subscribe(),
        beat: beat.subscribe(),
    }));
    (mode, beat, conn)
}

#[tokio::test(start_paused = true)]
async fn idle_link_pings_on_beat() {
    let (_mode, beat, conn) = idle_conn();
    let mut link = start(conn);
    let start = Instant::now();
    assert_eq!(pings(&frames_until(&mut link, start + secs(11)).await), 0);
    beat.send_replace(1);
    assert_eq!(pings(&frames_until(&mut link, start + secs(12)).await), 1);
}

#[tokio::test(start_paused = true)]
async fn default_idle_watch_does_not_spin() {
    let mut link = start(Arc::new(Plain));
    let start = Instant::now();
    assert_eq!(pings(&frames_until(&mut link, start + secs(9)).await), 0);
    assert_eq!(pings(&frames_until(&mut link, start + secs(31)).await), 3);
}

#[tokio::test(start_paused = true)]
async fn a_write_restarts_the_keepalive() {
    let mut link = start(Arc::new(Plain));
    let start = Instant::now();
    sleep(secs(6)).await;
    link.out.send(Frame::Ping).await.unwrap();
    assert_eq!(pings(&frames_until(&mut link, start + secs(15)).await), 1);
    assert_eq!(pings(&frames_until(&mut link, start + secs(17)).await), 1);
}

#[tokio::test(start_paused = true)]
async fn idle_link_sends_queued_frames_at_once() {
    let (_mode, _beat, conn) = idle_conn();
    let mut link = start(conn);
    let start = Instant::now();
    link.out.send(Frame::Ping).await.unwrap();
    assert!(read_frame(&mut link.wire).await.is_ok());
    assert_eq!(start.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn a_waiting_link_follows_the_mode() {
    let mode = watch::Sender::new(LinkMode::Normal);
    let beat = watch::Sender::new(0);
    let conn = Arc::new(Switched(IdleWatch {
        mode: mode.subscribe(),
        beat: beat.subscribe(),
    }));
    let mut link = start(conn);
    let start = Instant::now();
    assert_eq!(pings(&frames_until(&mut link, start + secs(3)).await), 0);
    beat.send_replace(1);
    mode.send_replace(LinkMode::IdleHere { peer_aware: false });
    assert_eq!(pings(&frames_until(&mut link, start + secs(4)).await), 1);
    assert_eq!(pings(&frames_until(&mut link, start + secs(22)).await), 0);
    beat.send_replace(2);
    assert_eq!(pings(&frames_until(&mut link, start + secs(23)).await), 1);
    mode.send_replace(LinkMode::Normal);
    assert_eq!(pings(&frames_until(&mut link, start + secs(32)).await), 0);
    assert_eq!(pings(&frames_until(&mut link, start + secs(34)).await), 1);
}

#[tokio::test(start_paused = true)]
async fn link_to_idle_peer_keeps_its_timer() {
    let mode = watch::Sender::new(LinkMode::IdleThere);
    let beat = watch::Sender::new(0);
    let conn = Arc::new(Switched(IdleWatch {
        mode: mode.subscribe(),
        beat: beat.subscribe(),
    }));
    let mut link = start(conn);
    let start = Instant::now();
    assert_eq!(pings(&frames_until(&mut link, start + secs(9)).await), 0);
    assert_eq!(pings(&frames_until(&mut link, start + secs(11)).await), 1);
    assert_eq!(pings(&frames_until(&mut link, start + secs(31)).await), 2);
}
