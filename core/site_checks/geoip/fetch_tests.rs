//! The country lookup's own socket: bound to the tunnel's interface when it is set, plain otherwise.

use super::*;
use crate::iface_bind::test_support::{loopback_name, MISSING_IFACE};
use crate::iface_bind::{check, BindError};

#[tokio::test]
async fn geoip_connect_uses_tunnel_iface() {
    // given: a live listener and an interface name that exists nowhere
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let target = listener.local_addr().unwrap();
    let iface = OutIface::new(Some(MISSING_IFACE));

    // when: the lookup connects
    let err = connect_source(target, &iface, SOURCE_REQUEST_LIMITS)
        .await
        .unwrap_err();

    // then: the name reached the socket, so the bind failed and nothing was dialed
    assert!(format!("{err:#}").contains(MISSING_IFACE), "{err:#}");
}

#[tokio::test]
async fn none_iface_connects_plain() {
    // given: a live listener and no interface at all
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let target = listener.local_addr().unwrap();

    // then: a plain connection works
    let plain = connect_source(target, &OutIface::default(), SOURCE_REQUEST_LIMITS).await;
    assert!(plain.is_ok());

    // and a loopback-bound one does too, where the kernel allows binding to a device
    let name = loopback_name();
    if matches!(check(&name), Err(BindError::NoPermission(_))) {
        return;
    }
    let bound = connect_source(target, &OutIface::new(Some(&name)), SOURCE_REQUEST_LIMITS).await;
    assert!(bound.is_ok());
}
