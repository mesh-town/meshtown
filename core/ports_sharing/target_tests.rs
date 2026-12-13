//! Sockets that `ShareTarget` opens.

use std::net::SocketAddrV4;

use super::*;

#[tokio::test]
async fn udp_socket_of_a_device_is_not_bound_to_loopback() {
    // given: a device at a private address
    let target = ShareTarget::Device("10.77.88.99:9".parse::<SocketAddrV4>().unwrap());
    // when: the socket is opened
    let Ok(socket) = target.connect_udp_via(same_address).await else {
        eprintln!("skipped: no route to a private address on this machine");
        return;
    };
    // then: the system chose the path, the socket is not tied to loopback
    assert!(!socket.local_addr().unwrap().ip().is_loopback());
}
