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
