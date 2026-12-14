//! Tests of the HTTP face for a used name: a refusal is `502` with the reason, a host that does not answer is
//! `504`. A used name never leaves by another way.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use super::rig_support::{Host, Rig, STAND};
use crate::config::config_file::NetSlotId;
use crate::proxy::serve::dispatch;
use crate::transport::net::facade::test_support::Probe;

const GET: &[u8] = b"GET http://stand.example/ HTTP/1.1\r\nHost: stand.example\r\n\r\n";
/// Longer than any time in the test; the clock may be paused, so a hang still ends the test.
const LONG: Duration = Duration::from_secs(3600);

/// Sends `GET` through the HTTP face of the guest; returns the client end.
async fn send_request(rig: &Rig) -> TcpStream {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, accepted) = tokio::join!(TcpStream::connect(addr), listener.accept());
    let (mut client, accepted) = (client.unwrap(), accepted.unwrap().0);
    let client_addr = client.local_addr().unwrap();
    let deadline = tokio::time::Instant::now() + LONG;
    let (cfg, nets) = (rig.main.cfg.clone(), rig.nets.clone());
    crate::node::output::spawn(dispatch(accepted, Some(cfg), nets, client_addr, deadline));
    client.write_all(GET).await.unwrap();
    client
}

/// The whole answer to the client.
async fn read_answer(mut client: TcpStream) -> String {
    let mut answer = Vec::new();
    let reading = client.read_to_end(&mut answer);
    tokio::time::timeout(LONG, reading)
        .await
        .expect("an answer")
        .unwrap();
    String::from_utf8_lossy(&answer).into_owned()
}

#[tokio::test]
async fn http_refusal_names_the_reason() {
    // given: the host of the name is offline
    let rig = Rig::start(Host::Offline).await;
    rig.use_names(&NetSlotId::main(), &[STAND]);

    // when
    let answer = read_answer(send_request(&rig).await).await;

    // then
    assert!(answer.starts_with("HTTP/1.1 502 Bad Gateway"), "{answer}");
    assert!(answer.ends_with("refused: member is offline"), "{answer}");
    rig.others.assert_untouched().await;
}

#[tokio::test]
async fn http_host_that_never_answers_is_a_gateway_timeout() {
    // given: the host takes the stream and never replies
    let probe = Probe::new();
    let rig = Rig::start(Host::Handler(probe.clone())).await;
    rig.use_names(&NetSlotId::main(), &[STAND]);

    // when: the request has reached the host; from then on only the wait for the reply is left, and the
    // paused clock makes it short
    let client = send_request(&rig).await;
    let _held = probe.next().await;
    tokio::time::pause();
    let answer = read_answer(client).await;

    // then
    assert!(
        answer.starts_with("HTTP/1.1 504 Gateway Timeout"),
        "{answer}"
    );
    assert!(
        answer.ends_with("refused: deadline expired (10 s)"),
        "{answer}"
    );
    rig.others.assert_untouched().await;
}
