use super::tun2proxy_args;

#[test]
fn tunnel_options_parse() {
    let args = tun2proxy_args(1080).expect("the fixed options are valid");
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
