//! The node's direct paths and exit read the process-wide tunnel interface handle, not a copy.

use super::*;
use crate::iface_bind::test_support::loopback_name;
use crate::transport::net_hyper::iface_hook::{set_out_iface, TEST_LOCK};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stack_installs_tunnel_iface() {
    let _name = TEST_LOCK.lock().await;
    // given: a started node
    let node = loopback_node().await;
    let handle = node.proxy_config().direct_iface;
    assert_eq!(handle.current(), None);
    // when: the process-wide name changes after the start
    set_out_iface(Some(&loopback_name()));
    let seen = handle.current().map(|n| n.to_string());
    set_out_iface(None);
    // then: the node's handle followed it
    assert_eq!(seen, Some(loopback_name()));
    node.shutdown().await;
}
