//! The process host turns the idle switch of the process on and off.

use super::*;
use crate::config::config_file::{self, CliOverrides, ConfigSource, PathRule};
use crate::node::node_ctl::NodeCtl;
use crate::web_gui::ConfigState;

/// Turns the idle switch off at the end of the test, also after a failure: all tests share the process.
struct IdleOff;

impl Drop for IdleOff {
    fn drop(&mut self) {
        idle::process().set(false);
    }
}

#[tokio::test]
async fn set_idle_turns_the_process_switch_on_and_off() {
    // given: a host with its main slot
    let dir = std::env::temp_dir().join(format!("mesh-idle-host-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = ConfigSource::File {
        path: dir.join(config_file::FILE_NAME),
        may_create: true,
        rule: PathRule::Explicit,
    };
    let run = config_file::prepare(&source, &CliOverrides::default(), true, 0).unwrap();
    let slots = HostSlots::with_main(
        NodeCtl::new(&run.effective_settings),
        ConfigState::from_run(&run),
    );
    let _off = IdleOff;

    // when / then
    slots.set_idle(true);
    assert!(idle::process().is_on());
    slots.set_idle(false);
    assert!(!idle::process().is_on());

    let _ = std::fs::remove_dir_all(&dir);
}
