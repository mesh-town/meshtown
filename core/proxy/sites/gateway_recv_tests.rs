//! Tests of the read half before the gateway of this node: what the gateway reads, byte for byte, with any cut of
//! the bytes of the client and any size of the buffer the gateway reads with.

use std::collections::VecDeque;
use std::time::Duration;

use tokio::io::{duplex, AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;

use super::*;
use crate::config::config_file::NetSlotId;
use crate::exit::udpgw_codec::{encode, Frame, FLAG_CLOSE, FLAG_DATA};
use crate::ports_sharing::sites::UsedSite;
use crate::transport::net::facade::test_support::pid;

const HELD: Duration = Duration::from_millis(200);
/// The sizes of the buffer of the reader: one byte, a few bytes, more than a frame.
const BUFFERS: [usize; 4] = [1, 3, 64, 4096];

/// The client: gives one piece per read, then the end of the stream.
struct Pieces(VecDeque<Vec<u8>>);

impl AsyncRead for Pieces {
    fn poll_read(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        out: &mut ReadBuf<'_>,
    ) -> Poll<Result<()>> {
        if let Some(mut piece) = self.0.pop_front() {
            let n = piece.len().min(out.remaining());
            out.put_slice(&piece[..n]);
            if n < piece.len() {
                self.0.push_front(piece.split_off(n));
            }
        }
        Poll::Ready(Ok(()))
    }
}

fn cut_in(bytes: &[u8], cut: usize) -> Pieces {
    Pieces(bytes.chunks(cut).map(<[u8]>::to_vec).collect())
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

fn frame_to(name: &str, flags: u8) -> Vec<u8> {
    let frame = Frame {
        flags,
        conn_id: 4,
        target: Some(Target::Domain(name.to_string(), 443)),
        data: b"payload".to_vec(),
    };
    encode(&frame).unwrap()
}

fn keepalive() -> Vec<u8> {
    encode(&Frame::keepalive(1)).unwrap()
}

/// Reads to the end with a buffer of `size` bytes; returns the bytes and the kind of the error that ended it.
async fn read_out(mut recv: BoxRecv, size: usize) -> (Vec<u8>, Option<ErrorKind>) {
    let (mut got, mut buf) = (Vec::new(), vec![0u8; size]);
    loop {
        match recv.read(&mut buf).await {
            Ok(0) => return (got, None),
            Ok(n) => got.extend_from_slice(&buf[..n]),
            Err(e) => return (got, Some(e.kind())),
        }
    }
}

#[tokio::test]
async fn gateway_drops_used_name_on_direct() {
    let nets = using(&["stand"]);
    let (before, after) = (frame_to("other.example", FLAG_DATA), keepalive());
    let input = [
        before.clone(),
        frame_to("STAND.", FLAG_DATA),
        frame_to("stand", FLAG_DATA | FLAG_CLOSE),
        after.clone(),
    ]
    .concat();
    for size in BUFFERS {
        let recv = gate_recv(Box::new(cut_in(&input, 5)), nets.clone(), "test");
        assert_eq!(
            read_out(recv, size).await,
            ([before.clone(), after.clone()].concat(), None)
        );
    }
}

#[tokio::test]
async fn split_and_joined_frames_pass() {
    let input = [
        keepalive(),
        frame_to("other.example", FLAG_DATA),
        keepalive(),
    ]
    .concat();
    for cut in [1, 2, 7, 64, usize::MAX] {
        for size in BUFFERS {
            let recv = gate_recv(Box::new(cut_in(&input, cut)), using(&["stand"]), "test");
            assert_eq!(
                read_out(recv, size).await,
                (input.clone(), None),
                "cut {cut}, buffer {size}"
            );
        }
    }
}

#[tokio::test]
async fn cut_frame_is_not_forwarded() {
    let cut = frame_to("other.example", FLAG_DATA);
    let input = [keepalive(), cut[..cut.len() - 1].to_vec()].concat();
    for size in BUFFERS {
        let recv = gate_recv(Box::new(cut_in(&input, 4)), using(&["stand"]), "test");
        assert_eq!(
            read_out(recv, size).await,
            (keepalive(), None),
            "buffer {size}"
        );
    }
}

#[tokio::test]
async fn bad_frame_ends_the_stream() {
    let input = [keepalive(), vec![0, 2, FLAG_DATA, 0], keepalive()].concat();
    for size in BUFFERS {
        let recv = gate_recv(Box::new(cut_in(&input, 3)), using(&["stand"]), "test");
        let (got, error) = read_out(recv, size).await;
        assert_eq!(got, keepalive(), "frames before it pass, none after it");
        assert_eq!(error, Some(ErrorKind::InvalidData));
    }
}

#[tokio::test]
async fn the_start_of_a_frame_is_not_given_before_the_frame_is_whole() {
    let frame = frame_to("other.example", FLAG_DATA);
    let (mut client, server) = duplex(1 << 16);
    let mut recv = gate_recv(Box::new(server), using(&["stand"]), "test");
    let mut buf = vec![0u8; 4096];
    client.write_all(&frame[..frame.len() - 1]).await.unwrap();
    assert!(
        timeout(HELD, recv.read(&mut buf)).await.is_err(),
        "nothing yet"
    );
    client.write_all(&frame[frame.len() - 1..]).await.unwrap();
    let n = timeout(HELD * 5, recv.read(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&buf[..n], frame);
}

#[tokio::test]
async fn use_applies_to_open_gateway_stream() {
    let nets = NetDirectory::default();
    let (mut client, server) = duplex(1 << 16);
    let mut recv = gate_recv(Box::new(server), nets.clone(), "test");
    let (mut buf, frame) = (vec![0u8; 4096], frame_to("stand", FLAG_DATA));
    client.write_all(&frame).await.unwrap();
    let n = recv.read(&mut buf).await.unwrap();
    assert_eq!(&buf[..n], frame, "before the use");
    set_used(&nets, &["stand"]);
    client
        .write_all(&[frame.clone(), keepalive()].concat())
        .await
        .unwrap();
    let n = recv.read(&mut buf).await.unwrap();
    assert_eq!(
        &buf[..n],
        keepalive(),
        "after the use the frame is gone and the next one comes"
    );
}

#[tokio::test]
async fn client_close_ends_gateway_stream() {
    let (mut client, server) = duplex(1 << 16);
    let recv = gate_recv(Box::new(server), using(&["stand"]), "test");
    client.write_all(&keepalive()).await.unwrap();
    client.shutdown().await.unwrap();
    assert_eq!(read_out(recv, 64).await, (keepalive(), None));
}
