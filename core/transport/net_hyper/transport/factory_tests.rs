use super::{base_factory, factory_for};
use crate::node::machine_memory::{recv_window, RecvWindow};

#[test]
fn lan_discovery_is_off_with_a_given_bootstrap() {
    let factory = factory_for(
        Some(vec!["127.0.0.1:1".into()]),
        None,
        recv_window(256, 0, None),
    );

    assert!(!factory.lan_discovery);
}

#[test]
fn lan_discovery_is_off_with_the_environment_defaults() {
    let factory = factory_for(None, None, recv_window(256, 0, None));

    assert!(!factory.lan_discovery);
}

#[test]
fn base_factory_sets_the_rule_and_the_budget() {
    for bootstrap in [Some(vec!["127.0.0.1:1".to_string()]), None] {
        // the automatic rule: the window cap, the budget and the switch
        let budget = 8 * 1024 * 1024;
        let auto = RecvWindow {
            max_bytes: 4_194_304,
            budget_bytes: Some(budget),
        };
        let limits = base_factory(bootstrap.clone(), auto).stream_limits;
        assert_eq!(limits.recv_window_max, Some(4_194_304));
        assert_eq!(limits.recv_budget, Some(budget));
        assert!(limits.recv_window_auto);
        assert_eq!(limits.send_window_max, None);
        assert_eq!(limits.write_high_watermark, None);

        // the fixed window: no budget, no rule
        let fixed = RecvWindow {
            max_bytes: 262_144,
            budget_bytes: None,
        };
        let limits = base_factory(bootstrap, fixed).stream_limits;
        assert_eq!(limits.recv_window_max, Some(262_144));
        assert_eq!(limits.recv_budget, None);
        assert!(!limits.recv_window_auto);
        assert_eq!(limits.send_window_max, None);
        assert_eq!(limits.write_high_watermark, None);
    }
}
