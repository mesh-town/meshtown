//! The link reader and the idle mode: the silence limit, the answers to an idle node, two real ends.

use super::idle_tests::{frames_until, pings, secs, start_with, switched, Link, Switched};
use super::*;
use crate::transport::net::idle::LinkMode;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::sync::watch;
use tokio::time::{sleep, sleep_until, timeout, Instant};

const AWARE: LinkMode = LinkMode::IdleHere { peer_aware: true };
const UNAWARE: LinkMode = LinkMode::IdleHere { peer_aware: false };

struct Fixture {
    mode: watch::Sender<LinkMode>,
    conn: Arc<Switched>,
    link: Link,
}

/// A link with the default limits, in the mode `mode` from its start.
fn fixture(mode: LinkMode) -> Fixture {
    let (mode, _beat, conn) = switched(mode);
    let link = start_with(conn.clone(), &Tuning::default());
    Fixture { mode, conn, link }
}

impl Fixture {
    async fn send(&mut self, frame: Frame) {
        write_frame(&mut self.link.send, &frame).await.unwrap();
    }

    /// The frames that the link writes in the next `span`.
    async fn written_for(&mut self, span: Duration) -> Vec<Frame> {
        frames_until(&mut self.link, Instant::now() + span).await
    }

    fn closes(&self) -> Vec<u32> {
        self.conn.closes.lock().unwrap().clone()
    }

    /// The link stays open until just before `at` and closes as silent just after it.
    async fn closes_at(&mut self, at: Instant) {
        sleep_until(at - secs(1)).await;
        assert_eq!(self.closes(), [0u32; 0], "closed too early");
        sleep_until(at + secs(1)).await;
        assert_eq!(self.closes(), [CLOSE_IDLE]);
        assert!(gone(&mut self.link.cmd), "no Gone");
    }
}

/// Reads all the queued commands; `true` if one of them is `Gone`.
fn gone(cmd: &mut mpsc::Receiver<TopicCmd>) -> bool {
    let mut found = false;
    while let Ok(next) = cmd.try_recv() {
        found |= matches!(next, TopicCmd::Gone { .. });
    }
    found
}

#[tokio::test(start_paused = true)]
async fn idle_there_link_sends_no_keepalive() {
    let mut f = fixture(LinkMode::Normal);
    assert_eq!(pings(&f.written_for(secs(3)).await), 0);
    f.mode.send_replace(LinkMode::IdleThere);
    assert_eq!(pings(&f.written_for(Duration::from_millis(1)).await), 1);
    // The same mode again is not a new change into it.
    f.mode.send_replace(LinkMode::IdleThere);
    assert_eq!(pings(&f.written_for(secs(60)).await), 0);
}

#[tokio::test(start_paused = true)]
async fn idle_there_answers_ping() {
    let mut f = fixture(LinkMode::IdleThere);
    assert_eq!(pings(&f.written_for(secs(1)).await), 0, "no ping at start");
    for _ in 0..2 {
        f.send(Frame::Ping).await;
        assert_eq!(pings(&f.written_for(secs(1)).await), 1);
    }
    let msg = Frame::Msg {
        ttl: 1,
        body: vec![1],
    };
    f.send(msg).await;
    assert_eq!(pings(&f.written_for(secs(1)).await), 0);
}

/// A link in `mode` gets a `Ping` and writes nothing back.
async fn does_not_echo(mode: LinkMode) {
    let mut f = fixture(mode);
    f.send(Frame::Ping).await;
    assert_eq!(pings(&f.written_for(secs(9)).await), 0);
    assert!(matches!(
        f.link.cmd.try_recv(),
        Ok(TopicCmd::Frame {
            frame: Frame::Ping,
            ..
        })
    ));
}

#[tokio::test(start_paused = true)]
async fn normal_link_does_not_echo() {
    does_not_echo(LinkMode::Normal).await;
}

#[tokio::test(start_paused = true)]
async fn idle_here_link_does_not_echo() {
    does_not_echo(AWARE).await;
    does_not_echo(UNAWARE).await;
}

/// A silent link in `mode` closes after `limit` seconds.
async fn silent_link_lives(mode: LinkMode, limit: u64) {
    let start = Instant::now();
    let mut f = fixture(mode);
    f.closes_at(start + secs(limit)).await;
}

#[tokio::test(start_paused = true)]
async fn idle_there_link_lives_74s() {
    silent_link_lives(LinkMode::IdleThere, 75).await;
}

#[tokio::test(start_paused = true)]
async fn silent_sleeper_link_lives_75_s() {
    silent_link_lives(LinkMode::SleeperThere, 75).await;
}

#[tokio::test(start_paused = true)]
async fn idle_here_aware_link_lives_74s() {
    silent_link_lives(AWARE, 75).await;
}

#[tokio::test(start_paused = true)]
async fn idle_here_unaware_keeps_30s() {
    silent_link_lives(UNAWARE, 30).await;
}

#[tokio::test(start_paused = true)]
async fn normal_keeps_30s() {
    silent_link_lives(LinkMode::Normal, 30).await;
}

#[tokio::test(start_paused = true)]
async fn mode_change_during_a_read_moves_the_limit() {
    let mut f = fixture(LinkMode::Normal);
    f.send(Frame::Ping).await;
    sleep(secs(5)).await;
    let change = Instant::now();
    f.mode.send_replace(LinkMode::IdleThere);
    f.closes_at(change + secs(75)).await;
}

#[tokio::test(start_paused = true)]
async fn leaving_idle_gives_a_full_limit() {
    let mut f = fixture(AWARE);
    sleep(secs(40)).await;
    let change = Instant::now();
    f.mode.send_replace(LinkMode::Normal);
    f.closes_at(change + secs(30)).await;
}

#[tokio::test(start_paused = true)]
async fn same_limit_keeps_the_deadline() {
    let start = Instant::now();
    let mut f = fixture(LinkMode::IdleThere);
    sleep(secs(30)).await;
    f.mode.send_replace(AWARE);
    sleep(secs(10)).await;
    f.mode.send_replace(LinkMode::IdleThere);
    f.closes_at(start + secs(75)).await;
}

#[tokio::test(start_paused = true)]
async fn mode_change_does_not_cut_a_frame() {
    let msg = Frame::Msg {
        ttl: 2,
        body: vec![7; 100],
    };
    let bytes = encoded(&msg).await;
    let (first, second) = bytes.split_at(bytes.len() / 2);
    let mut f = fixture(LinkMode::Normal);
    f.link.send.write_all(first).await.unwrap();
    sleep(secs(1)).await;
    f.mode.send_replace(LinkMode::IdleThere);
    sleep(secs(1)).await;
    f.link.send.write_all(second).await.unwrap();
    let next = timeout(secs(1), f.link.cmd.recv())
        .await
        .expect("a command");
    assert!(matches!(next, Some(TopicCmd::Frame { frame, .. }) if frame == msg));
}

/// The bytes of a frame on the wire.
async fn encoded(frame: &Frame) -> Vec<u8> {
    let (send, mut far) = tokio::io::duplex(4096);
    let mut send: BoxSend = Box::new(send);
    write_frame(&mut send, frame).await.unwrap();
    drop(send);
    let mut bytes = Vec::new();
    tokio::io::AsyncReadExt::read_to_end(&mut far, &mut bytes)
        .await
        .unwrap();
    bytes
}

#[tokio::test(start_paused = true)]
async fn idle_there_to_normal_resumes_keepalive() {
    let mut f = fixture(LinkMode::IdleThere);
    assert_eq!(pings(&f.written_for(secs(25)).await), 0);
    f.mode.send_replace(LinkMode::Normal);
    assert_eq!(pings(&f.written_for(secs(9)).await), 1);
    assert_eq!(pings(&f.written_for(secs(2)).await), 1);
}

#[tokio::test(start_paused = true)]
async fn leaving_idle_there_pings_at_once() {
    let mut f = fixture(LinkMode::IdleThere);
    f.send(Frame::Ping).await;
    assert_eq!(pings(&f.written_for(secs(1)).await), 1);
    assert_eq!(pings(&f.written_for(secs(19)).await), 0);
    f.mode.send_replace(LinkMode::Normal);
    assert_eq!(pings(&f.written_for(Duration::from_millis(1)).await), 1);
}

#[tokio::test(start_paused = true)]
async fn leaving_own_idle_to_an_idle_peer_pings_at_once() {
    let mut f = fixture(AWARE);
    assert_eq!(pings(&f.written_for(secs(3)).await), 0);
    f.mode.send_replace(LinkMode::IdleThere);
    assert_eq!(pings(&f.written_for(Duration::from_millis(1)).await), 1);
}

#[tokio::test(start_paused = true)]
async fn a_frame_at_the_deadline_wins() {
    let (_mode, _beat, conn) = switched(LinkMode::Normal);
    let mode = conn.idle_watch().mode;
    let mut silence = Silence::new(mode, secs(30), mpsc::channel(1).0);
    assert!(silence.guard(sleep(secs(30))).await.is_some());
}

#[tokio::test(start_paused = true)]
async fn writer_ends_with_the_link() {
    let f = fixture(LinkMode::Normal);
    let Link {
        out,
        send,
        wire: _wire,
        cmd: _cmd,
        mut tasks,
    } = f.link;
    // The reader ends on the end of its stream; the writer ends when no one holds its queue.
    drop((send, out));
    let both = async { while tasks.join_next().await.is_some() {} };
    timeout(secs(1), both).await.expect("a link task is alive");
}

#[tokio::test(start_paused = true)]
async fn phone_with_fixed_limit_stays_linked() {
    let mut f = fixture(LinkMode::Normal);
    f.send(Frame::Ping).await;
    sleep(Duration::from_millis(1)).await;
    f.mode.send_replace(LinkMode::IdleThere);
    let mut last = Instant::now();
    let mut next_ping = last + secs(20);
    let end = last + secs(200);
    while last < end {
        tokio::select! {
            read = timeout(secs(21), read_frame(&mut f.link.wire)) => {
                assert!(matches!(read, Ok(Ok(Frame::Ping))), "a gap: {read:?}");
                assert!(last.elapsed() <= secs(21), "a gap of {:?}", last.elapsed());
                last = Instant::now();
            }
            _ = sleep_until(next_ping) => {
                f.send(Frame::Ping).await;
                next_ping += secs(20);
            }
        }
    }
}

/// One end of a real link: the other end reads what this one writes.
struct End {
    mode: watch::Sender<LinkMode>,
    beat: watch::Sender<u64>,
    conn: Arc<Switched>,
    cmd: mpsc::Receiver<TopicCmd>,
    _out: mpsc::Sender<Frame>,
}

impl End {
    fn start(mode: LinkMode, pair: StreamPair, tasks: &mut JoinSet<()>) -> End {
        let (mode, beat, conn) = switched(mode);
        let (cmd_tx, cmd) = mpsc::channel(1024);
        let t = Tuning::default();
        let out = spawn_link(tasks, conn.peer(), 1, conn.clone(), pair, cmd_tx, &t);
        End {
            mode,
            beat,
            conn,
            cmd,
            _out: out,
        }
    }

    fn assert_open(&mut self) {
        assert_eq!(*self.conn.closes.lock().unwrap(), [0u32; 0]);
        assert!(!gone(&mut self.cmd), "Gone");
    }
}

fn two_ends(tasks: &mut JoinSet<()>) -> (End, End) {
    let (a_send, b_recv) = tokio::io::duplex(4096);
    let (b_send, a_recv) = tokio::io::duplex(4096);
    let a = StreamPair {
        send: Box::new(a_send),
        recv: Box::new(a_recv),
    };
    let b = StreamPair {
        send: Box::new(b_send),
        recv: Box::new(b_recv),
    };
    let phone = End::start(AWARE, a, tasks);
    let other = End::start(LinkMode::IdleThere, b, tasks);
    (phone, other)
}

/// Lets `span` pass with the beat of the phone every 20 s; both ends stay open.
async fn run(phone: &mut End, other: &mut End, span: Duration) {
    let end = Instant::now() + span;
    while Instant::now() < end {
        phone.beat.send_modify(|n| *n += 1);
        sleep(secs(20)).await;
        phone.assert_open();
        other.assert_open();
    }
}

#[tokio::test(start_paused = true)]
async fn two_links_survive_idle_and_back() {
    let mut tasks = JoinSet::new();
    let (mut phone, mut other) = two_ends(&mut tasks);
    run(&mut phone, &mut other, secs(600)).await;
    phone.mode.send_replace(LinkMode::Normal);
    other.mode.send_replace(LinkMode::Normal);
    run(&mut phone, &mut other, secs(120)).await;
}
