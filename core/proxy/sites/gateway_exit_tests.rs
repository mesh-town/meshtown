//! Tests of the gateway stream of a guest that goes to an exit: a frame to a used name never reaches the exit.
//! A SOCKS5 `CONNECT` to the gateway and an HTTP `CONNECT` to it take the same way. Frames that are not for a
//! used name reach the exit; they show the stream is alive, so the silence for the others means a drop.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::rig_support::{Host, Rig, PLAIN};
use super::socks_tests::greet;
use crate::config::config_file::NetSlotId;
use crate::exit::udpgw_codec::{self as codec, Frame, Target, FLAG_CLOSE, FLAG_DATA};
use crate::proxy::socks5::REP_OK;
use crate::transport::net::facade::test_support::within;

/// A SOCKS5 `CONNECT` to `240.0.0.1:7300`, the address of the gateway.
const GATEWAY: [u8; 10] = [5, 1, 0, 1, 240, 0, 0, 1, 0x1c, 0x84];
const HTTP_CONNECT: &[u8] = b"CONNECT 240.0.0.1:7300 HTTP/1.1\r\nHost: 240.0.0.1:7300\r\n\r\n";

fn data_to(target: Target, flags: u8) -> Vec<u8> {
    let frame = Frame {
        flags,
        conn_id: 9,
        target: Some(target),
        data: b"quic".to_vec(),
    };
    codec::encode(&frame).unwrap()
}

fn to_name(name: &str, flags: u8) -> Vec<u8> {
    data_to(Target::Domain(name.to_string(), 443), flags)
}

/// The name that ends the series: when it has arrived, every frame before it was either sent or dropped.
const LAST: &str = "last.example";

/// What a guest writes: frames to the used name in several forms, and frames to other destinations.
fn series() -> Vec<u8> {
    let ip: std::net::SocketAddr = "192.0.2.7:53".parse().unwrap();
    [
        to_name(PLAIN, FLAG_DATA),
        to_name("other.example", FLAG_DATA),
        to_name("PLAIN.Example.", FLAG_DATA),
        to_name(PLAIN, FLAG_DATA | FLAG_CLOSE),
        data_to(Target::Ip(ip), FLAG_DATA),
        to_name(LAST, FLAG_DATA),
    ]
    .concat()
}

/// Destinations of the data frames in `bytes`.
async fn destinations(bytes: &[u8]) -> Vec<Target> {
    let mut rest = bytes;
    let mut found = Vec::new();
    while let Ok(frame) = codec::read_frame(&mut rest).await {
        found.extend(frame.target);
    }
    found
}

/// Waits until the exit has the last frame of the series; returns the destinations that reached it.
async fn reached_exit(rig: &Rig) -> Vec<Target> {
    for _ in 0..100 {
        let found = destinations(&rig.others.exit_written()).await;
        if found.last() == Some(&Target::Domain(LAST.to_string(), 443)) {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the last frame did not reach the exit");
}

fn expected() -> Vec<Target> {
    vec![
        Target::Domain("other.example".to_string(), 443),
        Target::Ip("192.0.2.7:53".parse().unwrap()),
        Target::Domain(LAST.to_string(), 443),
    ]
}

async fn rig_using_plain() -> Rig {
    let rig = Rig::start_recording(Host::Real).await;
    rig.use_names(&NetSlotId::main(), &[PLAIN]);
    rig
}

/// A SOCKS5 `CONNECT` to the gateway; returns the client end after the reply.
async fn socks_gateway(rig: &Rig) -> TcpStream {
    let mut client = rig.client().await;
    greet(&mut client, false).await;
    client.write_all(&GATEWAY).await.unwrap();
    let mut reply = [0u8; 10];
    within("the reply", client.read_exact(&mut reply))
        .await
        .unwrap();
    assert_eq!(reply[1], REP_OK);
    client
}

#[tokio::test]
async fn gateway_drops_used_name_to_exit() {
    let rig = rig_using_plain().await;
    let mut client = socks_gateway(&rig).await;

    client.write_all(&series()).await.unwrap();

    assert_eq!(reached_exit(&rig).await, expected());
    assert_eq!(
        rig.others.resolver.hits(),
        0,
        "the exit is a stub: no DNS either"
    );
}

#[tokio::test]
async fn http_connect_to_the_gateway_is_filtered() {
    let rig = rig_using_plain().await;
    let mut client = rig.client().await;
    client.write_all(HTTP_CONNECT).await.unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let byte = within("the head", client.read_u8()).await.unwrap();
        head.push(byte);
    }
    assert!(head.starts_with(b"HTTP/1.1 200"), "{head:?}");

    client.write_all(&series()).await.unwrap();

    assert_eq!(reached_exit(&rig).await, expected());
}

#[tokio::test]
async fn use_applies_to_open_gateway_stream() {
    // given: a stream that is open and carried a frame to a name
    let rig = Rig::start_recording(Host::Real).await;
    let mut client = socks_gateway(&rig).await;
    client.write_all(&to_name(PLAIN, FLAG_DATA)).await.unwrap();
    let first = Target::Domain(PLAIN.to_string(), 443);
    for _ in 0..100 {
        if destinations(&rig.others.exit_written()).await == [first.clone()] {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // when: the guest starts to use the name and the same stream goes on
    rig.use_names(&NetSlotId::main(), &[PLAIN]);
    client.write_all(&series()).await.unwrap();

    // then: the frames to the name stop at once
    let mut all = vec![first];
    all.extend(expected());
    assert_eq!(reached_exit(&rig).await, all);
}

#[tokio::test]
async fn client_close_ends_gateway_stream() {
    // given: a stream with a frame that the exit has received
    let rig = rig_using_plain().await;
    let mut client = socks_gateway(&rig).await;
    client.write_all(&series()).await.unwrap();
    reached_exit(&rig).await;

    // when: the client closes its side
    client.shutdown().await.unwrap();

    // then: the client reads the end of the stream
    let mut rest = Vec::new();
    let ended = within("the end of the stream", client.read_to_end(&mut rest)).await;
    assert!(ended.is_ok());
}
