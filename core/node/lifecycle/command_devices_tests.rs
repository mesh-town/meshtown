//! Leaving a network clears the shared devices together with the published ports.

use std::net::SocketAddrV4;

use super::*;
use crate::ports_sharing::{Audience, Proto, SharedDevice};
use crate::web_gui::NodeControl;

#[tokio::test]
async fn leaving_the_network_clears_devices() {
    // given: settings with a device
    let mut settings = Settings::default();
    settings.net.ports_devices = vec![SharedDevice {
        port: 8080,
        proto: Proto::Tcp,
        name: "camera".into(),
        audience: Audience::All,
        address: "192.168.1.50:80".parse::<SocketAddrV4>().unwrap(),
    }];
    let ctl = NodeCtl::new(&settings);
    ctl.apply_config(&settings, &["ports.devices"]);
    assert_eq!(ctl.effective_settings().net.ports_devices.len(), 1);
    let relaunch = Relaunch {
        file: None,
        cli: crate::config::config_file::CliOverrides::default(),
        secret: NodeSecret::from_bytes(&[11u8; 32]),
        initial_domains: Vec::new(),
        blocked_domains: Vec::new(),
        test_net: None,
    };
    // when: the node leaves its network
    forget_network(
        &mut settings,
        &ctl,
        &relaunch,
        NodeSecret::from_bytes(&[12u8; 32]),
    );
    // then: no devices are left
    assert!(settings.net.ports_devices.is_empty());
    // and the settings kept inside `ctl` are clean too
    assert!(ctl.effective_settings().net.ports_devices.is_empty());
}
