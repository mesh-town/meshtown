//! Tests of the SOCKS5 face for a used name: `CONNECT` goes to the host of the name, with the login `direct`
//! and without it. A host that cannot be reached gives a refusal, and nothing leaves by another way.

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::rig_support::{Host, Rig, STAND};
use crate::config::config_file::NetSlotId;
use crate::proxy::socks5::{REP_HOST_UNREACHABLE, REP_OK};
use crate::transport::net::facade::test_support::within;

/// Without the login `direct`, then with it.
const LOGINS: [bool; 2] = [false, true];

/// The greeting of a client, with the login `direct` or without any login.
pub(super) async fn greet(client: &mut TcpStream, direct: bool) {
    let (hello, answer): (Vec<u8>, &[u8]) = match direct {
        false => (vec![5, 1, 0], &[5, 0]),
        true => (
            b"\x05\x02\x00\x02\x01\x06direct\x01x".to_vec(),
            &[5, 2, 1, 0],
        ),
    };
    client.write_all(&hello).await.unwrap();
    let mut got = vec![0u8; answer.len()];
    within("the greeting", client.read_exact(&mut got))
        .await
        .unwrap();
    assert_eq!(got, answer);
}

/// The greeting and a `CONNECT` request that names `STAND` as a domain; returns the reply code and the client end.
async fn connect(rig: &Rig, direct: bool) -> (u8, TcpStream) {
    let mut client = rig.client().await;
    greet(&mut client, direct).await;
    let mut request = vec![5, 1, 0, 3, STAND.len() as u8];
    request.extend_from_slice(STAND.as_bytes());
    request.extend_from_slice(&80u16.to_be_bytes());
    client.write_all(&request).await.unwrap();
    let mut reply = [0u8; 10];
    within("the reply", client.read_exact(&mut reply))
        .await
        .unwrap();
    (reply[1], client)
}

#[tokio::test]
async fn socks_connect_of_a_used_name_never_leaves_its_host() {
    // given: the host of the name is outside the network
    let rig = Rig::start(Host::Offline).await;
    rig.use_names(&NetSlotId::main(), &[STAND]);

    for direct in LOGINS {
        // when: a client asks for the name
        let (code, _client) = connect(&rig, direct).await;

        // then: the answer is a refusal
        assert_eq!(code, REP_HOST_UNREACHABLE, "login direct: {direct}");
    }

    // and: no other way saw a connection
    rig.others.assert_untouched().await;
}

#[tokio::test]
async fn socks_connect_of_a_used_name_reaches_its_host() {
    // given: the host of the name is in the network and its site echoes
    let rig = Rig::start(Host::Real).await;
    rig.use_names(&NetSlotId::main(), &[STAND]);

    for direct in LOGINS {
        // when: a client asks for the name and sends bytes
        let (code, mut client) = connect(&rig, direct).await;
        assert_eq!(code, REP_OK, "login direct: {direct}");
        client.write_all(b"hello site").await.unwrap();

        // then: the bytes come back from the site
        let mut back = [0u8; 10];
        within("the echo", client.read_exact(&mut back))
            .await
            .unwrap();
        assert_eq!(&back, b"hello site", "login direct: {direct}");
    }

    // and: the host looked the name up for each connection and no other way saw one
    assert_eq!(rig.main.calls.lookups(), vec![STAND, STAND]);
    rig.others.assert_untouched().await;
}
