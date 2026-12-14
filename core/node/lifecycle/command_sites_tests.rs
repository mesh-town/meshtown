//! Leaving a network clears the sites together with the published ports.

use super::*;
use crate::ports_sharing::{Audience, Site};
use crate::web_gui::NodeControl;

#[tokio::test]
async fn leaving_the_network_clears_sites() {
    // given: settings with a site
    let mut settings = Settings::default();
    settings.net.ports_sites = vec![Site {
        name: "stand.corp".into(),
        ports: vec![443],
        audience: Audience::All,
    }];
    let ctl = NodeCtl::new(&settings);
    ctl.apply_config(&settings, &["ports.sites"]);
    assert_eq!(ctl.effective_settings().net.ports_sites.len(), 1);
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
    // then: no sites are left
    assert!(settings.net.ports_sites.is_empty());
    // and the settings kept inside `ctl` are clean too
    assert!(ctl.effective_settings().net.ports_sites.is_empty());
}
