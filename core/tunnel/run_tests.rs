use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::{packet_information, retry_early, tun2proxy_args, MAX_SESSIONS};

#[test]
fn tunnel_options_parse() {
    let args = tun2proxy_args(1080, None).expect("the fixed options are valid");
    assert!(args.setup);
    assert!(args.ipv6_enabled);
    assert_eq!(args.udpgw_server, Some("240.0.0.1:7300".parse().unwrap()));
}

#[tokio::test]
async fn start_error_file_is_written_on_failed_start() {
    let dir = crate::tunnel::args_tests::tempfile_dir("start-error-written");
    let launch =
        crate::tunnel::launch::prepare(&dir, 1080, std::process::id(), &[], false).unwrap();
    // No token to read: the start fails at once, and says why.
    crate::tunnel::launch::remove_token(&dir);
    assert!(super::run_helper(launch.args).await.is_err());
    let said = crate::tunnel::launch::read_start_error(&dir).expect("a start error");
    assert!(said.contains("token"), "{said}");
    assert!(
        !said.contains('\n') && said.chars().count() <= 300,
        "{said}"
    );
}

#[test]
fn own_tunnel_address_matches_the_copy() {
    let own = std::net::IpAddr::V4(crate::iface_bind::OWN_TUNNEL_V4);
    assert_eq!(own, tun2proxy::TUN_IPV4);
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn own_gateway_matches_the_copy() {
    let own: std::net::IpAddr = super::dns::TUN_GATEWAY.parse().unwrap();
    assert_eq!(own, tun2proxy::TUN_GATEWAY);
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
#[test]
fn setup_gets_the_addresses_of_the_device() {
    // the route and the DNS server of the setup come from these fields
    let args = tun2proxy::tproxy_args();
    assert_eq!(args.tun_ip, tun2proxy::TUN_IPV4);
    assert_eq!(args.tun_netmask, tun2proxy::TUN_NETMASK);
    assert_eq!(args.tun_gateway, tun2proxy::TUN_GATEWAY);
}

#[cfg(target_os = "linux")]
#[test]
fn address_next_to_the_device_is_outside_its_network() {
    // the /30 network holds the device and its gateway only: 192.0.2.1 must not look local to the device
    let mask = u32::from(match tun2proxy::TUN_NETMASK {
        std::net::IpAddr::V4(m) => m,
        _ => unreachable!(),
    });
    let device = match tun2proxy::TUN_IPV4 {
        std::net::IpAddr::V4(a) => u32::from(a),
        _ => unreachable!(),
    };
    let other = u32::from(std::net::Ipv4Addr::new(192, 0, 2, 1));
    assert_ne!(other & mask, device & mask);
}

#[test]
fn same_network_tells_old_and_new_address_apart() {
    let ip = |t: &str| t.parse::<std::net::IpAddr>().unwrap();
    assert!(same_network(ip("10.0.0.33"), ip("10.0.0.0"), 8));
    assert!(!same_network(ip("192.0.2.33"), ip("10.0.0.0"), 8));
    assert!(!same_network(ip("192.0.2.33"), ip("192.168.0.0"), 16));
}

#[cfg(target_os = "linux")]
#[test]
fn tunnel_addresses_are_outside_the_local_networks() {
    use crate::tunnel::service::fence::local_networks;
    let inside = |ip: std::net::IpAddr| {
        local_networks()
            .into_iter()
            .any(|(net, len)| same_network(ip, net, len))
    };
    assert!(!inside(tun2proxy::TUN_IPV4));
    assert!(!inside(tun2proxy::TUN_GATEWAY));
}

fn same_network(ip: std::net::IpAddr, net: std::net::IpAddr, len: u8) -> bool {
    match (ip, net) {
        (std::net::IpAddr::V4(a), std::net::IpAddr::V4(b)) => {
            let mask = u32::MAX.checked_shl(32 - u32::from(len)).unwrap_or(0);
            u32::from(a) & mask == u32::from(b) & mask
        }
        _ => false,
    }
}

#[test]
fn packet_information_on_macos_only() {
    assert_eq!(packet_information(), cfg!(target_os = "macos"));
}

/// Runs `retry_early` over a start that always fails; returns how many times it was tried.
async fn failing_tries(early: Duration, stop: &CancellationToken) -> u32 {
    let tries = AtomicU32::new(0);
    let result = retry_early(2, early, Duration::from_millis(1), stop, || {
        tries.fetch_add(1, Ordering::SeqCst);
        async { Err(anyhow::anyhow!("down")) }
    })
    .await;
    assert!(result.is_err());
    tries.load(Ordering::SeqCst)
}

#[tokio::test]
async fn early_failure_is_retried_twice() {
    assert_eq!(
        failing_tries(Duration::from_secs(60), &CancellationToken::new()).await,
        3
    );
}

#[tokio::test]
async fn late_failure_is_not_retried() {
    assert_eq!(
        failing_tries(Duration::ZERO, &CancellationToken::new()).await,
        1
    );
}

#[tokio::test]
async fn cancelled_is_not_retried() {
    let stop = CancellationToken::new();
    stop.cancel();
    assert_eq!(failing_tries(Duration::from_secs(60), &stop).await, 1);
}

#[tokio::test]
async fn early_failure_then_success_ends_ok() {
    let tries = AtomicU32::new(0);
    let result = retry_early(
        2,
        Duration::from_secs(60),
        Duration::from_millis(1),
        &CancellationToken::new(),
        || {
            let n = tries.fetch_add(1, Ordering::SeqCst);
            async move {
                if n == 0 {
                    Err(anyhow::anyhow!("down"))
                } else {
                    Ok(())
                }
            }
        },
    )
    .await;
    assert!(result.is_ok());
    assert_eq!(tries.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn cancel_during_pause_ends_without_retry() {
    let stop = CancellationToken::new();
    let tries = AtomicU32::new(0);
    let run = retry_early(
        2,
        Duration::from_secs(60),
        Duration::from_secs(60),
        &stop,
        || {
            tries.fetch_add(1, Ordering::SeqCst);
            async { Err(anyhow::anyhow!("down")) }
        },
    );
    // The cancel comes while the run sleeps in its pause.
    let cancel = async {
        tokio::time::sleep(Duration::from_millis(20)).await;
        stop.cancel();
    };
    let (result, ()) = tokio::join!(tokio::time::timeout(Duration::from_secs(5), run), cancel);
    let result = result.expect("a cancel during the pause ends the retries");
    assert!(result.is_err());
    assert_eq!(tries.load(Ordering::SeqCst), 1);
}

#[test]
fn tun2proxy_args_with_name() {
    let args = tun2proxy_args(1080, Some("utun12")).unwrap();
    assert_eq!(args.tun.as_deref(), Some("utun12"));
}

#[test]
fn tun2proxy_args_without_name() {
    assert_eq!(tun2proxy_args(1080, None).unwrap().tun, None);
}

#[test]
fn tun2proxy_args_raise_session_limit() {
    let args = tun2proxy_args(1080, None).unwrap();
    assert_eq!(args.max_sessions, MAX_SESSIONS);
}
