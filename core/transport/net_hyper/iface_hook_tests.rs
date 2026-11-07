//! The tunnel interface handle: socket binding, the exit's choice and the manual network change event.

use super::*;
use crate::transport::net::contract::secret;
use crate::transport::net_hyper::{HyperOpts, HyperTransport};
use std::net::Ipv4Addr;

const LOOPBACK: &str = if cfg!(target_os = "linux") {
    "lo"
} else {
    "lo0"
};

fn local() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, 0))
}

#[test]
fn no_iface_binds_plain() {
    let tunnel = Tunnel::default();
    let sock = tunnel.bind(local()).expect("plain bind");
    assert!(sock.local_addr().unwrap().port() != 0);
}

#[test]
fn set_iface_binds_to_it() {
    let tunnel = Tunnel::default();
    tunnel.set(Some("no-such-iface0"));
    // A named interface goes through the binding facade: a missing one refuses (a plain bind would succeed).
    assert!(tunnel.bind(local()).is_err());
    tunnel.set(Some(LOOPBACK));
    if cfg!(any(target_os = "macos", target_os = "linux")) {
        assert!(tunnel.bind(local()).is_ok());
    }
}

/// The child of `udx_bind_goes_through_tunnel_hook`: the hook and the name are process-wide, so the check
/// runs in its own process (started by the parent with `UDX_HOOK_CHILD` set).
#[tokio::test]
#[ignore = "runs only as the child of udx_bind_goes_through_tunnel_hook"]
async fn udx_bind_hook_child() {
    if std::env::var_os(CHILD_VAR).is_none() {
        return;
    }
    // the production install point: a transport comes up, `factory_for` sets the hook
    let opts = HyperOpts {
        bootstrap: Some(vec!["127.0.0.1:1".to_string()]),
        ..Default::default()
    };
    let node = HyperTransport::bind(secret(1), opts).await.expect("node");
    drop(node);
    let rt = libudx::UdxRuntime::new().expect("runtime");
    set_out_iface(Some("no-such-iface0"));
    let socket = rt.create_socket().await.expect("socket");
    assert!(socket.bind(local()).await.is_err(), "bound past the hook");
    set_out_iface(None);
    let socket = rt.create_socket().await.expect("socket");
    socket.bind(local()).await.expect("plain bind again");
}

const CHILD_VAR: &str = "UDX_HOOK_CHILD";

#[test]
fn udx_bind_goes_through_tunnel_hook() {
    let exe = std::env::current_exe().expect("test binary");
    let out = std::process::Command::new(exe)
        .args(["--exact", "--ignored", "--nocapture"])
        .arg("transport::net_hyper::iface_hook::tests::udx_bind_hook_child")
        .env(CHILD_VAR, "1")
        .output()
        .expect("child runs");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("1 passed"));
}

#[test]
fn direct_path_uses_tunnel_iface() {
    // The direct paths hold a clone of the tunnel handle: a later `set` is seen through it.
    let tunnel = Tunnel::default();
    let direct = tunnel.iface();
    assert!(direct.current().is_none());
    tunnel.set(Some("en0"));
    assert_eq!(direct.current().as_deref(), Some("en0"));
}
