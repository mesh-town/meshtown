//! Tests for the login that marks a route (`wire.rs`).

use super::*;

/// Runs the server side against the bytes `client` writes; returns the verdict and everything the server answered.
async fn handshake(client_bytes: &[u8]) -> (Result<Login>, Vec<u8>) {
    let (mut client, mut server) = tokio::io::duplex(1024);
    client.write_all(client_bytes).await.unwrap();
    let verdict = negotiate_auth_method(&mut server).await;
    drop(server);
    let mut answer = Vec::new();
    client.read_to_end(&mut answer).await.unwrap();
    (verdict, answer)
}

fn with_login(login: &str) -> Vec<u8> {
    let mut bytes = vec![
        VERSION,
        2,
        METHOD_NO_AUTH,
        METHOD_USER_PASS,
        1,
        login.len() as u8,
    ];
    bytes.extend_from_slice(login.as_bytes());
    bytes.extend_from_slice(&[1, b'x']);
    bytes
}

#[tokio::test]
async fn direct_login_takes_the_direct_route() {
    let (verdict, answer) = handshake(&with_login("direct")).await;
    assert_eq!(verdict.unwrap(), Login::Direct);
    assert_eq!(answer, [VERSION, METHOD_USER_PASS, 1, 0]);
}

#[tokio::test]
async fn other_login_is_refused() {
    let (verdict, answer) = handshake(&with_login("someone")).await;
    assert!(verdict.is_err());
    assert_eq!(answer, [VERSION, METHOD_USER_PASS, 1, 1]);
}

#[tokio::test]
async fn no_auth_keeps_the_usual_route() {
    let (verdict, answer) = handshake(&[VERSION, 1, METHOD_NO_AUTH]).await;
    assert_eq!(verdict.unwrap(), Login::Usual);
    assert_eq!(answer, [VERSION, METHOD_NO_AUTH]);
}
