use super::tun2proxy_args;

#[test]
fn tunnel_options_parse() {
    let args = tun2proxy_args(1080).expect("the fixed options are valid");
    assert!(args.setup);
    assert!(args.ipv6_enabled);
    assert_eq!(args.udpgw_server, Some("240.0.0.1:7300".parse().unwrap()));
}
