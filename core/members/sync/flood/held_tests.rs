//! What a link to an idle node holds: a `hello` and the wait of `radio_on` end with a frame of that node.

use super::handle::TopicHandle;
use super::held::HELD_FRAMES;
use super::test_support::{probe_actor, TOPIC};
use super::topic::{spawn_topic, TopicCmd, TopicCtx};
use super::wire::{read_frame, write_frame, Frame, CLOSE_SLOW};
use super::{admit::admission_key, Tuning};
use crate::members::hello::hello_text;
use crate::transport::net::contract::{pid, SEED_A, SEED_B, SEED_C};
use crate::transport::net::id::PeerId;
use crate::transport::net::idle::{IdleWatch, LinkMode};
use crate::transport::net::stream::{BoxFuture, BoxRecv, BoxSend, StreamPair};
use crate::transport::net::transport::PeerConn;
use crate::transport::net::{LinkInfo, Membership, NetError, NetResult};
use bytes::Bytes;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tokio::task::AbortHandle;
use tokio::time::{sleep, timeout};

/// A connection in the mode that the test sets; records the `close` codes.
struct Conn {
    mode: watch::Sender<LinkMode>,
    closes: Mutex<Vec<u32>>,
}

impl PeerConn for Conn {
    fn peer(&self) -> PeerId {
        pid(SEED_B)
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
        unimplemented!("the actor does not read it")
    }
    fn close(&self, code: u32, _reason: &[u8]) {
        self.closes.lock().unwrap().push(code);
    }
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

/// The far end of one link.
struct Far {
    conn: Arc<Conn>,
    send: BoxSend,
    wire: BoxRecv,
}

impl Far {
    async fn say(&mut self, frame: Frame) {
        write_frame(&mut self.send, &frame).await.expect("written");
        sleep(Duration::from_millis(1)).await;
    }

    /// The bodies of the `Msg` frames that are on the wire now.
    async fn bodies(&mut self) -> Vec<Vec<u8>> {
        let mut seen = Vec::new();
        let wait = Duration::from_millis(1);
        while let Ok(Ok(frame)) = timeout(wait, read_frame(&mut self.wire)).await {
            if let Frame::Msg { body, .. } = frame {
                seen.push(body);
            }
        }
        seen
    }
}

struct Topic {
    cmd: mpsc::Sender<TopicCmd>,
    stop: AbortHandle,
}

impl Topic {
    fn new(tuning: Tuning) -> Topic {
        let (cmd, _events, stop) = spawn_topic(TopicCtx {
            me: pid(SEED_A),
            topic: TOPIC,
            admission_key: admission_key(&super::test_support::NETWORK),
            stack: Arc::default(),
            tuning,
        });
        Topic { cmd, stop }
    }

    /// A link with node `seed`, dialed by this node.
    async fn link(&self, seed: u8, mode: LinkMode) -> Far {
        let (send, wire) = tokio::io::duplex(1 << 16);
        let (far_send, recv) = tokio::io::duplex(1 << 16);
        let conn = Arc::new(Conn {
            mode: watch::Sender::new(mode),
            closes: Mutex::default(),
        });
        let linked = TopicCmd::Linked {
            peer: pid(seed),
            dialer: pid(SEED_A),
            conn: conn.clone(),
            pair: StreamPair {
                send: Box::new(send),
                recv: Box::new(recv),
            },
        };
        self.cmd.send(linked).await.expect("the actor is alive");
        sleep(Duration::from_millis(1)).await;
        Far {
            conn,
            send: Box::new(far_send),
            wire: Box::new(wire),
        }
    }

    async fn broadcast(&self, body: &[u8]) {
        let cmd = TopicCmd::Broadcast(Bytes::copy_from_slice(body));
        self.cmd.send(cmd).await.expect("the actor is alive");
        sleep(Duration::from_millis(1)).await;
    }

    async fn radio_on(&self, seed: u8) -> oneshot::Receiver<()> {
        let (done, ended) = oneshot::channel();
        let cmd = TopicCmd::RadioOn {
            peer: pid(seed),
            done,
        };
        self.cmd.send(cmd).await.expect("the actor is alive");
        sleep(Duration::from_millis(1)).await;
        ended
    }
}

fn hello(n: u64) -> Vec<u8> {
    hello_text(pid(SEED_C), n).into_bytes()
}

fn ended(wait: &mut oneshot::Receiver<()>) -> bool {
    !matches!(wait.try_recv(), Err(oneshot::error::TryRecvError::Empty))
}

#[tokio::test(start_paused = true)]
async fn hello_waits_for_a_frame_of_the_idle_node() {
    let topic = Topic::new(Tuning::default());
    let mut idle = topic.link(SEED_B, LinkMode::IdleThere).await;
    topic.broadcast(&hello(1)).await;
    assert!(idle.bodies().await.is_empty());
    idle.say(Frame::Ping).await;
    assert_eq!(idle.bodies().await, [hello(1)]);
}

#[tokio::test(start_paused = true)]
async fn relayed_hello_waits_for_a_frame_of_the_idle_node() {
    let topic = Topic::new(Tuning::default());
    let mut idle = topic.link(SEED_B, LinkMode::IdleThere).await;
    let mut author = topic.link(SEED_C, LinkMode::Normal).await;
    let body = hello(2);
    author.say(Frame::Msg { ttl: 2, body }).await;
    assert!(idle.bodies().await.is_empty());
    idle.say(Frame::Ping).await;
    assert_eq!(idle.bodies().await, [hello(2)]);
}

#[tokio::test(start_paused = true)]
async fn document_push_goes_to_the_idle_node_at_once() {
    let topic = Topic::new(Tuning::default());
    let mut idle = topic.link(SEED_B, LinkMode::IdleThere).await;
    topic.broadcast(b"a record").await;
    assert_eq!(idle.bodies().await, [b"a record".to_vec()]);
}

#[tokio::test(start_paused = true)]
async fn awake_and_sleeper_links_get_hello_at_once() {
    let modes = [
        LinkMode::Normal,
        LinkMode::SleeperThere,
        LinkMode::IdleHere { peer_aware: true },
    ];
    for mode in modes {
        let topic = Topic::new(Tuning::default());
        let mut far = topic.link(SEED_B, mode).await;
        topic.broadcast(&hello(1)).await;
        assert_eq!(far.bodies().await, [hello(1)], "{mode:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn held_hello_has_a_limit() {
    let topic = Topic::new(Tuning::default());
    let mut idle = topic.link(SEED_B, LinkMode::IdleThere).await;
    for n in 0..=HELD_FRAMES as u64 {
        topic.broadcast(&hello(n)).await;
    }
    idle.say(Frame::Ping).await;
    let got = idle.bodies().await;
    assert_eq!(got.len(), 128);
    assert_eq!(got.last(), Some(&hello(127)));
    assert_eq!(probe_actor(&topic.cmd).await.links, 1);
    assert!(idle.conn.closes.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn held_frames_that_overflow_the_queue_close_the_link() {
    let topic = Topic::new(Tuning {
        peer_write_queue_len: 2,
        ..Tuning::default()
    });
    let mut idle = topic.link(SEED_B, LinkMode::IdleThere).await;
    for n in 0..4 {
        topic.broadcast(&hello(n)).await;
    }
    assert!(idle.conn.closes.lock().unwrap().is_empty());
    idle.say(Frame::Ping).await;
    assert_eq!(*idle.conn.closes.lock().unwrap(), [CLOSE_SLOW]);
}

#[tokio::test(start_paused = true)]
async fn radio_on_ends_at_once_for_an_awake_node() {
    let topic = Topic::new(Tuning::default());
    let _far = topic.link(SEED_B, LinkMode::Normal).await;
    assert!(ended(&mut topic.radio_on(SEED_B).await));
    assert!(ended(&mut topic.radio_on(SEED_C).await), "no link");
}

#[tokio::test(start_paused = true)]
async fn radio_on_waits_for_a_frame_of_the_idle_node() {
    let topic = Topic::new(Tuning::default());
    let mut idle = topic.link(SEED_B, LinkMode::IdleThere).await;
    let mut wait = topic.radio_on(SEED_B).await;
    assert!(!ended(&mut wait));
    idle.say(Frame::Ping).await;
    assert!(ended(&mut wait));
}

#[tokio::test(start_paused = true)]
async fn radio_on_ends_when_the_link_is_gone() {
    let topic = Topic::new(Tuning::default());
    let idle = topic.link(SEED_B, LinkMode::IdleThere).await;
    let mut wait = topic.radio_on(SEED_B).await;
    assert!(!ended(&mut wait));
    drop(idle.send);
    sleep(Duration::from_millis(1)).await;
    assert!(ended(&mut wait));
}

#[tokio::test(start_paused = true)]
async fn radio_on_ends_when_the_link_is_replaced() {
    let topic = Topic::new(Tuning::default());
    let _old = topic.link(SEED_B, LinkMode::IdleThere).await;
    let mut wait = topic.radio_on(SEED_B).await;
    assert!(!ended(&mut wait));
    let _new = topic.link(SEED_B, LinkMode::IdleThere).await;
    assert!(ended(&mut wait));
}

#[tokio::test(start_paused = true)]
async fn frame_of_a_replaced_link_does_not_release_held_hello() {
    let topic = Topic::new(Tuning::default());
    let mut old = topic.link(SEED_B, LinkMode::IdleThere).await;
    let mut new = topic.link(SEED_B, LinkMode::IdleThere).await;
    topic.broadcast(&hello(1)).await;
    old.say(Frame::Ping).await;
    assert!(new.bodies().await.is_empty());
    new.say(Frame::Ping).await;
    assert_eq!(new.bodies().await, [hello(1)]);
}

/// The handle of the node over the same actor.
fn handle(topic: &Topic) -> TopicHandle {
    TopicHandle {
        cmd: topic.cmd.clone(),
        events: broadcast::Sender::new(1),
        stack: Arc::default(),
    }
}

#[tokio::test(start_paused = true)]
async fn handle_radio_on_waits_for_a_frame_of_the_idle_node() {
    let topic = Topic::new(Tuning::default());
    let mut idle = topic.link(SEED_B, LinkMode::IdleThere).await;
    let handle = handle(&topic);
    let mut wait = handle.radio_on(pid(SEED_B));
    assert!(timeout(Duration::from_secs(1), &mut wait).await.is_err());
    idle.say(Frame::Ping).await;
    assert!(timeout(Duration::from_secs(1), wait).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn handle_radio_on_ends_when_the_topic_is_closed() {
    let topic = Topic::new(Tuning::default());
    let _idle = topic.link(SEED_B, LinkMode::IdleThere).await;
    let handle = handle(&topic);
    let mut wait = handle.radio_on(pid(SEED_B));
    assert!(timeout(Duration::from_secs(1), &mut wait).await.is_err());
    topic.stop.abort();
    assert!(timeout(Duration::from_secs(1), wait).await.is_ok());
}
