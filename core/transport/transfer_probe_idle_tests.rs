//! The volume probe in idle mode. The stub connection gives each opened stream to the test.

use super::*;
use crate::transport::net::idle::{IdleWatch, LinkMode};
use crate::transport::net::stream::BoxFuture;
use crate::transport::net::{LinkInfo, NetResult, NodeSecret};
use tokio::io::DuplexStream;
use tokio::sync::{mpsc, watch};

struct Stub {
    mode: watch::Sender<LinkMode>,
    opened: mpsc::UnboundedSender<DuplexStream>,
}

impl PeerConn for Stub {
    fn peer(&self) -> PeerId {
        NodeSecret::from_bytes(&[5; 32]).peer_id()
    }
    fn stable_id(&self) -> u64 {
        1
    }
    fn open(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        let (near, far) = tokio::io::duplex(64 * 1024);
        let _ = self.opened.send(far);
        let (recv, send) = tokio::io::split(near);
        Box::pin(async {
            Ok(StreamPair {
                send: Box::new(send),
                recv: Box::new(recv),
            })
        })
    }
    fn accept(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        Box::pin(async { Err(NetError::Closed) })
    }
    fn link(&self) -> LinkInfo {
        unimplemented!("the probe does not read the link")
    }
    fn close(&self, _code: u32, _reason: &[u8]) {}
    fn closed(&self) -> BoxFuture<'_, ()> {
        Box::pin(std::future::pending())
    }
    fn idle_watch(&self) -> IdleWatch {
        IdleWatch {
            mode: self.mode.subscribe(),
            ..IdleWatch::normal()
        }
    }
}

const INTERVAL_SECS: u64 = 10;

struct Running {
    conn: Arc<Stub>,
    streams: mpsc::UnboundedReceiver<DuplexStream>,
    ok: Arc<AtomicUsize>,
}

/// Starts the probe loop on an idle connection, without the first delay.
fn start_idle() -> Running {
    let (opened, streams) = mpsc::unbounded_channel();
    let conn = Arc::new(Stub {
        mode: watch::Sender::new(LinkMode::IdleHere { peer_aware: false }),
        opened,
    });
    let ok = Arc::new(AtomicUsize::new(0));
    let settings = ProbeSettings {
        first_delay: Duration::ZERO,
        interval_secs: Arc::new(AtomicU64::new(INTERVAL_SECS)),
        ok_probe_count: ok.clone(),
        exits: watch::channel(Default::default()).1,
        full_cycle: false,
    };
    crate::node::output::spawn(send_probes_while_open(conn.clone(), conn.peer(), settings));
    Running { conn, streams, ok }
}

#[tokio::test(start_paused = true)]
async fn probe_skipped_while_idle() {
    let mut run = start_idle();
    sleep(Duration::from_secs(3 * INTERVAL_SECS + 1)).await;
    assert!(run.streams.try_recv().is_err(), "a stream was opened");
    assert_eq!(run.ok.load(Ordering::Relaxed), 0);
}

#[tokio::test(start_paused = true)]
async fn probe_skipped_while_idle_with_aware_peer() {
    let mut run = start_idle();
    run.conn
        .mode
        .send_replace(LinkMode::IdleHere { peer_aware: true });
    sleep(Duration::from_secs(3 * INTERVAL_SECS + 1)).await;
    assert!(run.streams.try_recv().is_err(), "a stream was opened");
}

#[tokio::test(start_paused = true)]
async fn probe_skipped_to_idle_peer() {
    let mut run = start_idle();
    run.conn.mode.send_replace(LinkMode::IdleThere);
    sleep(Duration::from_secs(3 * INTERVAL_SECS + 1)).await;
    assert!(run.streams.try_recv().is_err(), "a stream was opened");
    run.conn.mode.send_replace(LinkMode::Normal);
    let limit = Duration::from_secs(INTERVAL_SECS);
    assert_eq!(next_probe_size(&mut run, limit).await, PROBE_SIZES_BYTES[0]);
}

#[tokio::test(start_paused = true)]
async fn probe_resumes_after_idle_off() {
    let mut run = start_idle();
    // Three idle turns: a turn number that moves in idle mode would change the first size.
    sleep(Duration::from_secs(2 * INTERVAL_SECS + 1)).await;
    run.conn.mode.send_replace(LinkMode::Normal);
    let wait = Duration::from_secs(INTERVAL_SECS);
    let mut far = timeout(wait, run.streams.recv())
        .await
        .expect("no probe after idle off")
        .expect("the probe loop is alive");
    let mut size = [0u8; 4];
    far.read_exact(&mut size).await.unwrap();
    assert_eq!(u32::from_le_bytes(size) as usize, PROBE_SIZES_BYTES[0]);
}

/// The size at the head of the next probe; the stream is then dropped, which ends the probe.
async fn next_probe_size(run: &mut Running, limit: Duration) -> usize {
    let mut far = timeout(limit, run.streams.recv())
        .await
        .expect("no probe in time")
        .expect("the probe loop is alive");
    let mut size = [0u8; 4];
    far.read_exact(&mut size).await.unwrap();
    u32::from_le_bytes(size) as usize
}

#[tokio::test(start_paused = true)]
async fn next_turn_after_idle_takes_the_next_size() {
    let mut run = start_idle();
    // Three idle turns: a turn number that moves in idle mode would change the first size.
    sleep(Duration::from_secs(2 * INTERVAL_SECS + 1)).await;
    run.conn.mode.send_replace(LinkMode::Normal);
    let limit = Duration::from_secs(2 * INTERVAL_SECS);
    assert_eq!(next_probe_size(&mut run, limit).await, PROBE_SIZES_BYTES[0]);
    assert_eq!(next_probe_size(&mut run, limit).await, PROBE_SIZES_BYTES[1]);
}

#[tokio::test(start_paused = true)]
async fn probe_runs_to_a_sleeper() {
    let mut run = start_idle();
    run.conn.mode.send_replace(LinkMode::SleeperThere);
    let limit = Duration::from_secs(INTERVAL_SECS);
    assert_eq!(next_probe_size(&mut run, limit).await, PROBE_SIZES_BYTES[0]);
}
