//! Tests of the UDP face for a used name: a datagram to the name never leaves the guest, not by an exit, not
//! directly and not through DNS. The login `direct` opens an association that sends from the node itself, so
//! the resolver sees a lookup of every name that is not dropped.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};

use super::rig_support::{Host, Rig, PLAIN};
use super::socks_tests::greet;
use crate::config::config_file::NetSlotId;
use crate::proxy::socks5::{encode_udp_request, Target};
use crate::transport::net::facade::test_support::within;

/// The bytes of a UDP ASSOCIATE request for the address 0.0.0.0:0.
const ASSOCIATE: [u8; 10] = [5, 3, 0, 1, 0, 0, 0, 0, 0, 0];

/// The control connection of a new association and the address the client sends its datagrams to.
async fn associate(rig: &Rig, direct: bool) -> (TcpStream, std::net::SocketAddr) {
    let mut control = rig.client().await;
    greet(&mut control, direct).await;
    control.write_all(&ASSOCIATE).await.unwrap();
    let mut reply = [0u8; 10];
    within("the reply", control.read_exact(&mut reply))
        .await
        .unwrap();
    assert_eq!(reply[1], 0, "the association is open");
    let ip = std::net::Ipv4Addr::new(reply[4], reply[5], reply[6], reply[7]);
    let port = u16::from_be_bytes([reply[8], reply[9]]);
    (control, (ip, port).into())
}

async fn send(socket: &UdpSocket, to: std::net::SocketAddr, name: &str) {
    let bytes = encode_udp_request(&Target::Domain(name.to_string()), 443, b"quic").unwrap();
    socket.send_to(&bytes, to).await.unwrap();
}

#[tokio::test]
async fn assoc_direct_drops_used_name() {
    // given: the guest uses a name that DNS would answer, and a direct association is open
    let rig = Rig::start(Host::Real).await;
    rig.use_names(&NetSlotId::main(), &[PLAIN]);
    let (_control, relay) = associate(&rig, true).await;
    let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();

    // when: datagrams go to the used name, also written with capitals and a final dot
    for written in [PLAIN, "PLAIN.example.", "Plain.Example"] {
        send(&client, relay, written).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;

    // then: nothing left by any way, DNS included
    rig.others.assert_untouched().await;

    // and: a name that is not used does go out, so the silence above is the drop and not a dead path
    send(&client, relay, "other.example").await;
    for _ in 0..50 {
        if rig.others.resolver.hits() > 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the datagram to an unused name did not reach the resolver");
}
