use std::time::Duration;

use super::*;

#[tokio::test(start_paused = true)]
async fn ready_once_probe_sees_tunnel() {
    let mut calls = 0;
    let start = tokio::time::Instant::now();
    let ready = wait_routes(
        || {
            calls += 1;
            calls == 3
        },
        Duration::from_millis(20),
        Duration::from_secs(10),
    )
    .await;
    assert!(ready);
    assert_eq!(calls, 3);
    assert_eq!(start.elapsed(), Duration::from_millis(40));
}

#[tokio::test(start_paused = true)]
async fn gives_up_after_limit() {
    let start = tokio::time::Instant::now();
    let ready = wait_routes(
        || false,
        Duration::from_millis(30),
        Duration::from_millis(100),
    )
    .await;
    assert!(!ready);
    assert_eq!(start.elapsed(), Duration::from_millis(100));
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn tunnel_address_only() {
    let ok = |s: &str| is_tunnel(Ok(s.parse().unwrap()));
    assert!(ok(&tun2proxy::TUN_IPV4.to_string()));
    assert!(!ok("10.0.0.5"));
    assert!(!ok("192.168.1.20"));
    assert!(!ok("::1"));
    assert!(!is_tunnel(Err(
        std::io::ErrorKind::NetworkUnreachable.into()
    )));
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn one_half_is_not_enough() {
    let tun = || Ok(tun2proxy::TUN_IPV4.to_string().parse().unwrap());
    let other = || Ok("192.168.1.20".parse().unwrap());
    let none = || Err(std::io::ErrorKind::NetworkUnreachable.into());
    assert!(!all_through([tun(), other()]));
    assert!(!all_through([tun(), none()]));
    assert!(all_through([tun(), tun()]));
    let firsts: Vec<u8> = PROBES
        .iter()
        .map(|p| p.parse::<std::net::SocketAddrV4>().unwrap().ip().octets()[0])
        .collect();
    assert!(firsts.iter().any(|o| *o < 128), "{firsts:?}");
    assert!(firsts.iter().any(|o| *o >= 128), "{firsts:?}");
}
