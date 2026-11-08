//! The restarts the tunnel control asks of the slot map.

use std::sync::Arc;

use super::*;
use crate::config::config_file::{
    self, CliOverrides, ConfigSource, NetSlotId, RunConfig, Settings,
};
use crate::members::network_key::NetworkKey;
use crate::node::node_ctl::NodeCtl;
use crate::node::NodeConfig;
use crate::web_gui::ActionError;
use crate::web_gui::{ConfigState, SlotHandle};

fn run_config() -> RunConfig {
    config_file::prepare(&ConfigSource::Disabled, &CliOverrides::default(), false, 0).unwrap()
}

fn add_idle(slots: &HostSlots, id: &str) -> Arc<NodeCtl> {
    add_slot(slots, id, NodeCtl::new(&Settings::default()))
}

fn add_slot(slots: &HostSlots, id: &str, ctl: Arc<NodeCtl>) -> Arc<NodeCtl> {
    let handle = SlotHandle {
        id: NetSlotId::parse(id).unwrap(),
        node: ctl.clone(),
        config: Arc::new(std::sync::Mutex::new(ConfigState::from_run(&run_config()))),
    };
    slots
        .push_slot(handle, ctl.clone(), async { Ok(()) })
        .unwrap();
    ctl
}

#[tokio::test]
async fn rebind_restarts_every_slot() {
    let main = NodeCtl::new(&Settings::default());
    let slots = HostSlots::with_main(main.clone(), ConfigState::from_run(&run_config()));
    let _second = add_idle(&slots, "ab2c3d");
    let restarts = slots.restarters();
    assert_eq!(restarts.len(), 2);
    let answers: Vec<_> = restarts.iter().map(|restart| restart()).collect();
    assert_eq!(answers[0], answers[1]);
}

#[tokio::test]
async fn rebind_restarts_each_slot_itself() {
    let main = NodeCtl::new_without_network(&Settings::default());
    let slots = HostSlots::with_main(main.clone(), ConfigState::from_run(&run_config()));
    let mut settings = Settings::default();
    settings.net.network_key = Some(super::super::test_keys::managed_text(1));
    let key = NetworkKey::generate().unwrap();
    let node = crate::node::start_node(NodeConfig::for_loopback_test(key))
        .await
        .unwrap();
    let second = NodeCtl::new(&settings);
    second.attach(&node);
    add_slot(&slots, "ab2c3d", second.clone());
    let answers: Vec<_> = slots.restarters().iter().map(|restart| restart()).collect();
    assert!(
        matches!(answers[0], Err(ActionError::NoNetwork(_))),
        "{answers:?}"
    );
    assert_eq!(answers[1], Ok(()));
    assert!(matches!(
        second.request_restart(),
        Err(ActionError::Busy(_))
    ));
    second.detach(crate::web_gui::NodeStatus::Stopping);
    node.shutdown().await;
}
