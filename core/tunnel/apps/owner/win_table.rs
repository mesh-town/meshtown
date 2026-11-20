//! The system's connection tables (`GetExtended*Table`, owner process id): the process behind a local end.

use std::ffi::c_void;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use tun2proxy::Proto;
use windows_sys::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID,
    MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, MIB_UDP6ROW_OWNER_PID, MIB_UDP6TABLE_OWNER_PID,
    MIB_UDPROW_OWNER_PID, MIB_UDPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};

/// One row of a table: the local end and the owner.
struct Row {
    addr: IpAddr,
    port: u16,
    pid: u32,
}

/// The process id that owns the local end `src` of a connection of the given transport.
pub(super) fn owner_pid(src: SocketAddr, proto: Proto) -> Option<u32> {
    let rows = match (proto, src.is_ipv4()) {
        (Proto::Tcp, true) => tcp4(),
        (Proto::Tcp, false) => tcp6(),
        (Proto::Udp, true) => udp4(),
        (Proto::Udp, false) => udp6(),
    };
    // A row bound to the unspecified address owns every local address; a row of the exact address wins.
    let mine = |r: &&Row| r.port == src.port();
    let rows: Vec<&Row> = rows.iter().filter(mine).collect();
    let exact = rows.iter().find(|r| r.addr == src.ip());
    exact
        .or_else(|| rows.iter().find(|r| r.addr.is_unspecified()))
        .map(|r| r.pid)
}

/// The table's bytes, in words so the rows are aligned; grown until the system says it fits.
fn fetch(call: impl Fn(*mut c_void, &mut u32) -> u32) -> Vec<u32> {
    let mut size = 0u32;
    call(std::ptr::null_mut(), &mut size);
    for _ in 0..8 {
        size += size / 8 + 1024;
        let mut buf = vec![0u32; (size as usize).div_ceil(4)];
        match call(buf.as_mut_ptr().cast(), &mut size) {
            0 => return buf,
            code if code == ERROR_INSUFFICIENT_BUFFER => continue,
            _ => break,
        }
    }
    Vec::new()
}

fn port_of(raw: u32) -> u16 {
    u16::from_be(raw as u16)
}

fn v4(raw: u32) -> IpAddr {
    IpAddr::V4(Ipv4Addr::from(raw.to_ne_bytes()))
}

fn tcp4() -> Vec<Row> {
    let buf = fetch(|p, n| unsafe {
        GetExtendedTcpTable(p, n, 0, AF_INET as u32, TCP_TABLE_OWNER_PID_ALL, 0)
    });
    // SAFETY: the table starts with its row count and holds that many rows; the buffer is word-aligned.
    let rows = unsafe {
        table_rows::<MIB_TCPTABLE_OWNER_PID, MIB_TCPROW_OWNER_PID>(&buf, |t| {
            (t.dwNumEntries, t.table.as_ptr())
        })
    };
    rows.iter()
        .map(|r| Row {
            addr: v4(r.dwLocalAddr),
            port: port_of(r.dwLocalPort),
            pid: r.dwOwningPid,
        })
        .collect()
}

fn tcp6() -> Vec<Row> {
    let buf = fetch(|p, n| unsafe {
        GetExtendedTcpTable(p, n, 0, AF_INET6 as u32, TCP_TABLE_OWNER_PID_ALL, 0)
    });
    // SAFETY: as in `tcp4`.
    let rows = unsafe {
        table_rows::<MIB_TCP6TABLE_OWNER_PID, MIB_TCP6ROW_OWNER_PID>(&buf, |t| {
            (t.dwNumEntries, t.table.as_ptr())
        })
    };
    rows.iter()
        .map(|r| Row {
            addr: IpAddr::V6(Ipv6Addr::from(r.ucLocalAddr)),
            port: port_of(r.dwLocalPort),
            pid: r.dwOwningPid,
        })
        .collect()
}

fn udp4() -> Vec<Row> {
    let buf = fetch(|p, n| unsafe {
        GetExtendedUdpTable(p, n, 0, AF_INET as u32, UDP_TABLE_OWNER_PID, 0)
    });
    // SAFETY: as in `tcp4`.
    let rows = unsafe {
        table_rows::<MIB_UDPTABLE_OWNER_PID, MIB_UDPROW_OWNER_PID>(&buf, |t| {
            (t.dwNumEntries, t.table.as_ptr())
        })
    };
    rows.iter()
        .map(|r| Row {
            addr: v4(r.dwLocalAddr),
            port: port_of(r.dwLocalPort),
            pid: r.dwOwningPid,
        })
        .collect()
}

fn udp6() -> Vec<Row> {
    let buf = fetch(|p, n| unsafe {
        GetExtendedUdpTable(p, n, 0, AF_INET6 as u32, UDP_TABLE_OWNER_PID, 0)
    });
    // SAFETY: as in `tcp4`.
    let rows = unsafe {
        table_rows::<MIB_UDP6TABLE_OWNER_PID, MIB_UDP6ROW_OWNER_PID>(&buf, |t| {
            (t.dwNumEntries, t.table.as_ptr())
        })
    };
    rows.iter()
        .map(|r| Row {
            addr: IpAddr::V6(Ipv6Addr::from(r.ucLocalAddr)),
            port: port_of(r.dwLocalPort),
            pid: r.dwOwningPid,
        })
        .collect()
}

/// The rows of a table in `buf`; `head` gives the row count and the first row.
///
/// # Safety
/// `buf` holds a table of type `T` filled in by the system, or is empty.
unsafe fn table_rows<'a, T, R>(buf: &'a [u32], head: impl Fn(&T) -> (u32, *const R)) -> &'a [R] {
    if buf.len() * 4 < std::mem::size_of::<T>() {
        return &[];
    }
    let (count, first) = head(&*buf.as_ptr().cast::<T>());
    std::slice::from_raw_parts(first, count as usize)
}
