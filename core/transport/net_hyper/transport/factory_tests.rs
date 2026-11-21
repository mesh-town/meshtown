use super::{base_factory, factory_for};

#[test]
fn lan_discovery_is_off_with_a_given_bootstrap() {
    let factory = factory_for(Some(vec!["127.0.0.1:1".into()]), None, 262_144);

    assert!(!factory.lan_discovery);
}

#[test]
fn lan_discovery_is_off_with_the_environment_defaults() {
    let factory = factory_for(None, None, 262_144);

    assert!(!factory.lan_discovery);
}

#[test]
fn base_factory_limits_the_receive_window() {
    for bootstrap in [Some(vec!["127.0.0.1:1".to_string()]), None] {
        for window in [4_194_304, 262_144] {
            let limits = base_factory(bootstrap.clone(), window).stream_limits;

            assert_eq!(limits.recv_window_max, Some(window));
            assert_eq!(limits.send_window_max, None);
            assert_eq!(limits.write_high_watermark, None);
        }
    }
}
