//! The restarts the tunnel control asks of the slot map.

use std::sync::Arc;

use super::*;
use crate::config::config_file::{
    self, CliOverrides, ConfigSource, NetSlotId, RunConfig, Settings,
};
use crate::node::node_ctl::NodeCtl;
use crate::web_gui::{ConfigState, SlotHandle};

fn run_config() -> RunConfig {
    config_file::prepare(&ConfigSource::Disabled, &CliOverrides::default(), false, 0).unwrap()
}

fn add_idle(slots: &HostSlots, id: &str) -> Arc<NodeCtl> {
    let ctl = NodeCtl::new(&Settings::default());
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
