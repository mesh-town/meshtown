//! The process host answers the browser probe from the board of its proxy front.

use std::sync::Arc;

use super::*;
use crate::config::config_file::{self, CliOverrides, ConfigSource, PathRule, ProcessSettings};
use crate::node::node_ctl::NodeCtl;
use crate::proxy::ProxySeat;
use crate::web_gui::ConfigState;

const ID: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "ffffffffffffffffffffffffffffffff";

#[tokio::test]
async fn process_host_reads_probes_of_its_proxy_front() {
    // given: a host whose seat holds a proxy front with one noted mark
    let dir = std::env::temp_dir().join(format!("mesh-probe-host-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = ConfigSource::File {
        path: dir.join(config_file::FILE_NAME),
        may_create: true,
        rule: PathRule::Explicit,
    };
    let run = config_file::prepare(&source, &CliOverrides::default(), true, 0).unwrap();
    let settings = ProcessSettings {
        socks_port: 0,
        ..ProcessSettings::default()
    };
    let front = ProxyFront::bind(&settings)
        .await
        .expect("a free loopback port");
    let slots = HostSlots::with_main(
        NodeCtl::new(&run.effective_settings),
        ConfigState::from_run(&run),
    );
    slots.set_proxy_seat(Arc::new(ProxySeat::new(
        Some(front.clone()),
        NetSlotId::main(),
    )));
    front.probes().note(ID);

    // when / then
    assert!(slots.browser_probe_seen(ID));
    assert!(!slots.browser_probe_seen(OTHER));

    front.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}
