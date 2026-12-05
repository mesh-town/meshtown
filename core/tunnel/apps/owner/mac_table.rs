//! The sockets of all processes (`libproc`): the process behind a local end.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use tun2proxy::Proto;

use super::mac_sys::{self, INFO_WORDS};
use super::pick::{pick_owner, Row};

// Offsets in a `socket_fdinfo` (`proc_info.h`): a 24-byte `proc_fileinfo`, then `socket_info`, whose protocol
// part starts with `in_sockinfo` (also at the start of `tcp_sockinfo`).
const SOI: usize = 24;
const SOI_PROTOCOL: usize = SOI + 156;
const SOI_KIND: usize = SOI + 232;
const INI: usize = SOI + 240;
const INI_LPORT: usize = INI + 4;
const INI_VFLAG: usize = INI + 24;
const INI_LADDR: usize = INI + 48;
const INI_END: usize = INI + 64;
const SOCKINFO_IN: i32 = 1;
const SOCKINFO_TCP: i32 = 2;
const INI_IPV4: u8 = 1;
const INI_IPV6: u8 = 2;

/// The process id that owns the local end `src` of a connection over the given transport.
pub(super) fn owner_pid(src: SocketAddr, proto: Proto) -> Option<u32> {
    let mut rows = Vec::new();
    for pid in mac_sys::pids() {
        for fd in mac_sys::socket_fds(pid) {
            let Some((words, len)) = mac_sys::socket_info(pid, fd) else {
                continue;
            };
            rows.extend(parse_row(&bytes_of(&words), len, proto, pid as u32));
        }
    }
    pick_owner(src, &rows)
}

fn bytes_of(words: &[u64; INFO_WORDS]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_ne_bytes()).collect()
}

fn word(buf: &[u8], at: usize) -> [u8; 4] {
    [buf[at], buf[at + 1], buf[at + 2], buf[at + 3]]
}

fn int(buf: &[u8], at: usize) -> i32 {
    i32::from_ne_bytes(word(buf, at))
}

/// The row of one `socket_fdinfo` (`len` valid bytes of `buf`) if it is an Internet socket of transport `proto`.
/// The port is stored in network byte order, in a four-byte integer.
pub(super) fn parse_row(buf: &[u8], len: usize, proto: Proto, pid: u32) -> Option<Row> {
    if len < INI_END || buf.len() < INI_END {
        return None;
    }
    let wanted = match proto {
        Proto::Tcp => (6, SOCKINFO_TCP),
        Proto::Udp => (17, SOCKINFO_IN),
    };
    let kind = int(buf, SOI_KIND);
    if int(buf, SOI_PROTOCOL) != wanted.0 || (kind != wanted.1 && kind != SOCKINFO_IN) {
        return None;
    }
    let port = u16::from_be(int(buf, INI_LPORT) as u16);
    let addr = local_addr(buf)?;
    Some(Row { addr, port, pid })
}

/// The local address: a dual-stack or IPv6 socket carries it as IPv6, an IPv4 one in the last word of the union.
fn local_addr(buf: &[u8]) -> Option<IpAddr> {
    let flag = buf[INI_VFLAG];
    if flag & INI_IPV6 != 0 {
        let raw: [u8; 16] = buf[INI_LADDR..INI_LADDR + 16].try_into().ok()?;
        return Some(IpAddr::V6(Ipv6Addr::from(raw)));
    }
    if flag & INI_IPV4 == 0 {
        return None;
    }
    let at = INI_LADDR + 12;
    Some(IpAddr::V4(Ipv4Addr::from([
        buf[at],
        buf[at + 1],
        buf[at + 2],
        buf[at + 3],
    ])))
}

#[cfg(test)]
#[path = "mac_table_tests.rs"]
mod mac_table_tests;
