//! The macOS socket table: the real lookup of our own sockets and the reading of a row.

use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};

use super::*;

#[test]
fn finds_own_pid_by_local_port() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let me = std::process::id();
    assert_eq!(
        owner_pid(client.local_addr().unwrap(), Proto::Tcp),
        Some(me)
    );
    let a = UdpSocket::bind("127.0.0.1:0").unwrap();
    let b = UdpSocket::bind("127.0.0.1:0").unwrap();
    a.connect(b.local_addr().unwrap()).unwrap();
    assert_eq!(owner_pid(a.local_addr().unwrap(), Proto::Udp), Some(me));
}

#[test]
fn unknown_port_is_none() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let src: SocketAddr = ([127, 0, 0, 1], port).into();
    assert_eq!(owner_pid(src, Proto::Tcp), None);
    assert_eq!(owner_pid(src, Proto::Udp), None);
}

fn fake(
    protocol: i32,
    kind: i32,
    port_net: u16,
    flag: u8,
    laddr_at: usize,
    laddr: &[u8],
) -> Vec<u8> {
    let mut buf = vec![0u8; INI_END + 8];
    buf[SOI_PROTOCOL..SOI_PROTOCOL + 4].copy_from_slice(&protocol.to_ne_bytes());
    buf[SOI_KIND..SOI_KIND + 4].copy_from_slice(&kind.to_ne_bytes());
    buf[INI_LPORT..INI_LPORT + 4].copy_from_slice(&i32::from(port_net).to_ne_bytes());
    buf[INI_VFLAG] = flag;
    buf[laddr_at..laddr_at + laddr.len()].copy_from_slice(laddr);
    buf
}

#[test]
fn port_byte_order() {
    // Port 5000 = 0x1388, stored as the network bytes 0x13 0x88 read as a native 16-bit value.
    let net = u16::from_ne_bytes(5000u16.to_be_bytes());
    let buf = fake(
        6,
        SOCKINFO_TCP,
        net,
        INI_IPV4,
        INI_LADDR + 12,
        &[10, 0, 0, 2],
    );
    let row = parse_row(&buf, buf.len(), Proto::Tcp, 7).unwrap();
    assert_eq!((row.port, row.pid), (5000, 7));
    assert_eq!(row.addr, IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2)));
    let udp = fake(
        17,
        SOCKINFO_IN,
        net,
        INI_IPV6,
        INI_LADDR,
        &Ipv6Addr::LOCALHOST.octets(),
    );
    assert_eq!(
        parse_row(&udp, udp.len(), Proto::Udp, 7).unwrap().addr,
        IpAddr::V6(Ipv6Addr::LOCALHOST)
    );
    assert!(parse_row(&udp, udp.len(), Proto::Tcp, 7).is_none());
    assert!(parse_row(&udp, 10, Proto::Udp, 7).is_none());
}

#[test]
fn pids_include_launchd() {
    assert!(mac_sys::pids().contains(&1));
}

#[test]
fn rejects_foreign_kind_and_unset_family() {
    let net = u16::from_ne_bytes(5000u16.to_be_bytes());
    let generic = fake(6, 0, net, INI_IPV4, INI_LADDR + 12, &[10, 0, 0, 2]);
    assert!(parse_row(&generic, generic.len(), Proto::Tcp, 7).is_none());
    let unset = fake(6, SOCKINFO_TCP, net, 0, INI_LADDR + 12, &[10, 0, 0, 2]);
    assert!(parse_row(&unset, unset.len(), Proto::Tcp, 7).is_none());
}

#[test]
fn system_owner_names_own_exe() {
    use crate::tunnel::apps::OwnerLookup;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let owners = super::super::SystemOwners::default();
    let image = owners
        .image_of(client.local_addr().unwrap(), Proto::Tcp)
        .unwrap();
    let exe = std::env::current_exe().unwrap().canonicalize().unwrap();
    assert_eq!(std::path::Path::new(&image).canonicalize().unwrap(), exe);
}
