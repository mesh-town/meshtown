//! Tests of the gateway stream that a guest opens with the login `direct`: the gateway of this node serves it, and
//! a frame to a used name never reaches the gateway, so DNS does not see the name.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::rig_support::{Host, Rig, PLAIN};
use super::socks_tests::greet;
use crate::config::config_file::NetSlotId;
use crate::exit::udpgw_codec::{self as codec, Frame, Target, FLAG_DATA};
use crate::proxy::socks5::REP_OK;
use crate::transport::net::facade::test_support::within;

/// A SOCKS5 `CONNECT` to `240.0.0.1:7300`, the address of the gateway.
const GATEWAY: [u8; 10] = [5, 1, 0, 1, 240, 0, 0, 1, 0x1c, 0x84];

/// A data frame for `name`. Every `conn_id` is its own lookup: a later frame of the same `conn_id` may end an earlier
/// lookup before it reaches the resolver.
fn to_name(conn_id: u16, name: &str) -> Vec<u8> {
    let frame = Frame {
        flags: FLAG_DATA,
        conn_id,
        target: Some(Target::Domain(name.to_string(), 443)),
        data: b"quic".to_vec(),
    };
    codec::encode(&frame).unwrap()
}

fn keepalive(conn_id: u16) -> Vec<u8> {
    codec::encode(&Frame::keepalive(conn_id)).unwrap()
}

/// A SOCKS5 `CONNECT` to the gateway with the login `direct`; returns the client end after the reply.
async fn direct_gateway(rig: &Rig) -> TcpStream {
    let mut client = rig.client().await;
    greet(&mut client, true).await;
    client.write_all(&GATEWAY).await.unwrap();
    let mut reply = [0u8; 10];
    within("the reply", client.read_exact(&mut reply))
        .await
        .unwrap();
    assert_eq!(reply[1], REP_OK);
    client
}

/// Waits for the answer to a keepalive with `conn_id`: when it has come, the frames before it were read.
async fn answered(client: &mut TcpStream, conn_id: u16) {
    client.write_all(&keepalive(conn_id)).await.unwrap();
    let frame = within("the keepalive reply", codec::read_frame(client))
        .await
        .unwrap();
    assert_eq!(
        (frame.conn_id, frame.flags),
        (conn_id, codec::FLAG_KEEPALIVE)
    );
}

#[tokio::test]
async fn gateway_drops_used_name_on_direct() {
    // given: the guest uses a name that DNS would answer, and a direct gateway stream is open
    let rig = Rig::start(Host::Real).await;
    rig.use_names(&NetSlotId::main(), &[PLAIN]);
    let mut client = direct_gateway(&rig).await;

    // when: frames to the used name go in, written in several forms, and a keepalive after them
    for (conn_id, written) in [(9, PLAIN), (10, "PLAIN.Example."), (11, "plain.example.")] {
        client.write_all(&to_name(conn_id, written)).await.unwrap();
    }
    answered(&mut client, 1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;

    // then: the stream is alive and nothing left by any way, DNS included
    rig.others.assert_untouched().await;

    // and: a name that is not used does go out, so the silence above is the drop and not a dead path
    client
        .write_all(&to_name(12, "other.example"))
        .await
        .unwrap();
    for _ in 0..50 {
        if rig.others.resolver.hits() > 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the frame to an unused name did not reach the resolver");
}

#[tokio::test]
async fn use_applies_to_open_direct_gateway_stream() {
    // given: an open stream that carried a frame to the name before the guest used it
    let rig = Rig::start(Host::Real).await;
    let mut client = direct_gateway(&rig).await;
    client.write_all(&to_name(9, PLAIN)).await.unwrap();
    for _ in 0..50 {
        if rig.others.resolver.hits() > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let before = rig.others.resolver.hits();
    assert!(before > 0, "the name reaches DNS before the use");

    // when: the guest starts to use the name and the same stream goes on
    rig.use_names(&NetSlotId::main(), &[PLAIN]);
    client.write_all(&to_name(9, PLAIN)).await.unwrap();
    answered(&mut client, 2).await;
    tokio::time::sleep(Duration::from_millis(300)).await;

    // then: DNS did not see the name again
    assert_eq!(rig.others.resolver.hits(), before);
}
