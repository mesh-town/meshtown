//! Tests of the write half before an exit: what the exit gets, byte for byte, with a slow or a blocked exit.

use std::sync::{Arc, Mutex};
use std::task::Waker;
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::time::timeout;

use super::*;
use crate::config::config_file::NetSlotId;
use crate::exit::udpgw_codec::{encode, Frame, FLAG_CLOSE, FLAG_DATA};
use crate::ports_sharing::sites::UsedSite;
use crate::transport::net::facade::test_support::pid;

const HELD: Duration = Duration::from_millis(200);

/// What the exit got and whether it can take bytes now.
#[derive(Default)]
struct Wire {
    bytes: Vec<u8>,
    closed: bool,
    blocked: bool,
    waker: Option<Waker>,
}

type SharedWire = Arc<Mutex<Wire>>;

/// The exit end: takes at most `chunk` bytes per write, and takes nothing while the wire is blocked.
struct Exit {
    wire: SharedWire,
    chunk: usize,
}

impl AsyncWrite for Exit {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<Result<usize>> {
        let mut wire = self.wire.lock().unwrap();
        if wire.blocked {
            wire.waker = Some(cx.waker().clone());
            return Poll::Pending;
        }
        let n = buf.len().min(self.chunk);
        wire.bytes.extend_from_slice(&buf[..n]);
        Poll::Ready(Ok(n))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<()>> {
        self.wire.lock().unwrap().closed = true;
        Poll::Ready(Ok(()))
    }
}

fn block(wire: &SharedWire, blocked: bool) {
    let mut wire = wire.lock().unwrap();
    wire.blocked = blocked;
    if let Some(waker) = wire.waker.take().filter(|_| !blocked) {
        waker.wake();
    }
}

fn got(wire: &SharedWire) -> Vec<u8> {
    wire.lock().unwrap().bytes.clone()
}

fn using(names: &[&str]) -> NetDirectory {
    let nets = NetDirectory::default();
    set_used(&nets, names);
    nets
}

fn set_used(nets: &NetDirectory, names: &[&str]) {
    let list: Vec<UsedSite> = names
        .iter()
        .map(|name| UsedSite {
            name: name.to_string(),
            node: pid(2),
        })
        .collect();
    nets.set_used_sites(&NetSlotId::main(), &list);
}

/// A gated write half of an exit that takes `chunk` bytes per write.
fn gated(nets: &NetDirectory, chunk: usize) -> (BoxSend, SharedWire) {
    let wire = SharedWire::default();
    let exit = Exit {
        wire: wire.clone(),
        chunk,
    };
    (gate_send(Box::new(exit), nets.clone(), "test"), wire)
}

fn frame_to(name: &str, flags: u8) -> Vec<u8> {
    let target = Target::Domain(name.to_string(), 443);
    let frame = Frame {
        flags,
        conn_id: 4,
        target: Some(target),
        data: b"payload".to_vec(),
    };
    encode(&frame).unwrap()
}

fn keepalive() -> Vec<u8> {
    encode(&Frame::keepalive(1)).unwrap()
}

/// Writes `bytes` in pieces of `cut` bytes.
async fn write_in_pieces(send: &mut BoxSend, bytes: &[u8], cut: usize) {
    for piece in bytes.chunks(cut) {
        send.write_all(piece).await.unwrap();
    }
}

#[tokio::test]
async fn gateway_drops_used_name_to_exit() {
    let (mut send, wire) = gated(&using(&["stand"]), usize::MAX);
    let (before, after) = (frame_to("other.example", FLAG_DATA), keepalive());
    let all = [before.clone(), frame_to("STAND.", FLAG_DATA), after.clone()].concat();
    send.write_all(&all).await.unwrap();
    send.shutdown().await.unwrap();
    assert_eq!(got(&wire), [before, after].concat());
}

#[tokio::test]
async fn data_with_close_flag_is_dropped() {
    let (mut send, wire) = gated(&using(&["stand"]), usize::MAX);
    send.write_all(&frame_to("stand", FLAG_DATA | FLAG_CLOSE))
        .await
        .unwrap();
    send.shutdown().await.unwrap();
    assert!(got(&wire).is_empty());
}

#[tokio::test]
async fn split_and_joined_frames_pass() {
    let input = [
        keepalive(),
        frame_to("other.example", FLAG_DATA),
        keepalive(),
    ]
    .concat();
    for (cut, chunk) in [
        (1, usize::MAX),
        (2, 3),
        (7, 1),
        (usize::MAX, 5),
        (usize::MAX, usize::MAX),
    ] {
        let (mut send, wire) = gated(&using(&["stand"]), chunk);
        write_in_pieces(&mut send, &input, cut).await;
        send.flush().await.unwrap();
        assert_eq!(got(&wire), input, "cut {cut}, exit takes {chunk}");
    }
}

#[tokio::test]
async fn use_applies_to_open_gateway_stream() {
    let nets = NetDirectory::default();
    let (mut send, wire) = gated(&nets, usize::MAX);
    let frame = frame_to("stand", FLAG_DATA);
    send.write_all(&frame).await.unwrap();
    set_used(&nets, &["stand"]);
    send.write_all(&frame).await.unwrap();
    send.write_all(&keepalive()).await.unwrap();
    set_used(&nets, &[]);
    send.write_all(&frame).await.unwrap();
    send.flush().await.unwrap();
    assert_eq!(got(&wire), [frame.clone(), keepalive(), frame].concat());
}

#[tokio::test]
async fn client_close_ends_gateway_stream() {
    let (mut send, wire) = gated(&using(&["stand"]), usize::MAX);
    send.write_all(&keepalive()).await.unwrap();
    send.shutdown().await.unwrap();
    assert!(
        wire.lock().unwrap().closed,
        "the exit sees the end of the stream"
    );
}

#[tokio::test]
async fn cut_frame_is_not_forwarded() {
    let (mut send, wire) = gated(&using(&["stand"]), usize::MAX);
    let cut = frame_to("other.example", FLAG_DATA);
    send.write_all(&keepalive()).await.unwrap();
    send.write_all(&cut[..cut.len() - 1]).await.unwrap();
    send.shutdown().await.unwrap();
    assert_eq!(got(&wire), keepalive());
    assert!(wire.lock().unwrap().closed);
}

#[tokio::test]
async fn bad_frame_ends_the_stream() {
    let (mut send, wire) = gated(&using(&["stand"]), usize::MAX);
    send.write_all(&keepalive()).await.unwrap();
    let error = send.write_all(&[0, 2, FLAG_DATA, 0]).await.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidData);
    assert!(
        send.write_all(&keepalive()).await.is_err(),
        "the stream stays ended"
    );
    send.shutdown().await.unwrap();
    assert_eq!(got(&wire), keepalive());
}

#[tokio::test]
async fn slow_exit_holds_the_client() {
    let (mut send, wire) = gated(&using(&["stand"]), usize::MAX);
    block(&wire, true);
    let (first, second) = (keepalive(), frame_to("other.example", FLAG_DATA));
    // The first frame is taken and waits for the exit; the next write waits for room.
    send.write_all(&first).await.unwrap();
    let held = timeout(HELD, send.write_all(&second)).await;
    assert!(
        held.is_err(),
        "the client waits while the exit takes nothing"
    );
    assert!(got(&wire).is_empty());
    block(&wire, false);
    send.write_all(&second).await.unwrap();
    send.flush().await.unwrap();
    assert_eq!(got(&wire), [first, second].concat());
}

#[tokio::test]
async fn shutdown_writes_the_ready_frame_first() {
    let (mut send, wire) = gated(&using(&["stand"]), usize::MAX);
    block(&wire, true);
    send.write_all(&keepalive()).await.unwrap();
    assert!(
        timeout(HELD, send.shutdown()).await.is_err(),
        "the frame is not out yet"
    );
    assert!(!wire.lock().unwrap().closed);
    block(&wire, false);
    send.shutdown().await.unwrap();
    let wire = wire.lock().unwrap();
    assert_eq!(wire.bytes, keepalive());
    assert!(wire.closed);
}
