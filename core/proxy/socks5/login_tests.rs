//! Tests for the login that marks a route (`wire.rs`).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::*;

/// Runs the server side against the bytes `client` writes; returns the verdict and everything the server answered.
async fn handshake(client_bytes: &[u8]) -> (Result<Login>, Vec<u8>) {
    handshake_from(IpAddr::V4(Ipv4Addr::LOCALHOST), client_bytes).await
}

/// The same, for a client connecting from `peer`.
async fn handshake_from(peer: IpAddr, client_bytes: &[u8]) -> (Result<Login>, Vec<u8>) {
    let (mut client, mut server) = tokio::io::duplex(1024);
    client.write_all(client_bytes).await.unwrap();
    let verdict = negotiate_auth_method(&mut server, peer).await;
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
async fn other_login_takes_the_usual_route() {
    let (verdict, answer) = handshake(&with_login("someone")).await;
    assert_eq!(verdict.unwrap(), Login::Usual);
    assert_eq!(answer, [VERSION, METHOD_USER_PASS, 1, 0]);
}

#[tokio::test]
async fn only_user_pass_offered_with_other_login() {
    let mut bytes = with_login("someone");
    bytes[1] = 1;
    bytes.remove(2);
    let (verdict, answer) = handshake(&bytes).await;
    assert_eq!(verdict.unwrap(), Login::Usual);
    assert_eq!(answer, [VERSION, METHOD_USER_PASS, 1, 0]);
}

#[tokio::test]
async fn wrong_login_version_is_refused() {
    let mut bytes = with_login("direct");
    bytes[4] = 2;
    let (verdict, answer) = handshake(&bytes).await;
    assert!(verdict.is_err());
    assert_eq!(answer, [VERSION, METHOD_USER_PASS, 1, 1]);
}

#[tokio::test]
async fn direct_from_lan_takes_the_usual_route() {
    let lan = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 5));
    let (verdict, _) = handshake_from(lan, &with_login("direct")).await;
    assert_eq!(verdict.unwrap(), Login::Usual);
    for local in [
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
    ] {
        let (verdict, _) = handshake_from(local, &with_login("direct")).await;
        assert_eq!(verdict.unwrap(), Login::Direct);
    }
}

#[tokio::test]
async fn no_auth_keeps_the_usual_route() {
    let (verdict, answer) = handshake(&[VERSION, 1, METHOD_NO_AUTH]).await;
    assert_eq!(verdict.unwrap(), Login::Usual);
    assert_eq!(answer, [VERSION, METHOD_NO_AUTH]);
}

#[tokio::test]
async fn outside_login_gives_outside_from_any_peer() {
    let remote = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7));
    for peer in [remote, IpAddr::V4(Ipv4Addr::LOCALHOST)] {
        let (verdict, answer) = handshake_from(peer, &with_login("outside")).await;
        assert_eq!(verdict.unwrap(), Login::Outside, "{peer}");
        assert_eq!(answer, [VERSION, METHOD_USER_PASS, 1, 0]);
    }
}

#[tokio::test]
async fn outside_member_login_from_any_peer() {
    let remote = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7));
    for peer in [remote, IpAddr::V4(Ipv4Addr::LOCALHOST)] {
        let (verdict, answer) = handshake_from(peer, &with_login("outside-member")).await;
        assert_eq!(verdict.unwrap(), Login::OutsideMember, "{peer}");
        assert_eq!(answer, [VERSION, METHOD_USER_PASS, 1, 0]);
    }
}
