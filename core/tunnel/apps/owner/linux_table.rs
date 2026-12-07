//! The Linux socket tables (`/proc/net/{tcp,tcp6,udp,udp6}`) and the process list (`/proc/<pid>/fd`): the program
//! behind a local end. The root is a parameter, so a test reads a folder of its own; the logic has no system calls
//! apart from reading files.

use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::Path;

use tun2proxy::Proto;

use super::pick::{pick_owner, Row};

/// The program that owns the local end `src` of a connection over the given transport, as the path of its executable.
pub(super) fn image_of(root: &Path, src: SocketAddr, proto: Proto) -> Option<String> {
    let inode = owner_inode(root, src, proto)?;
    let pid = pid_of_inode(root, inode)?;
    exe_of(root, pid)
}

/// The inode of the socket that owns `src`, from the IPv4 and IPv6 tables of the transport together.
fn owner_inode(root: &Path, src: SocketAddr, proto: Proto) -> Option<u64> {
    let names = match proto {
        Proto::Tcp => ["tcp", "tcp6"],
        Proto::Udp => ["udp", "udp6"],
    };
    let rows: Vec<Row<u64>> = names
        .iter()
        .filter_map(|name| fs::read_to_string(root.join("net").join(name)).ok())
        .flat_map(|text| parse_table(&text))
        .collect();
    pick_owner(src, &rows)
}

/// The rows of one table. The header, a bad row and a row of inode 0 (`TIME_WAIT`) give nothing.
pub(super) fn parse_table(text: &str) -> Vec<Row<u64>> {
    text.lines().skip(1).filter_map(parse_row).collect()
}

/// A row reads `sl local_address rem_address st tx:rx tr:when retrnsmt uid timeout inode ...`.
fn parse_row(line: &str) -> Option<Row<u64>> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let (addr, port) = parse_local(fields.get(1)?)?;
    let pid: u64 = fields.get(9)?.parse().ok()?;
    Some(Row { addr, port, pid }).filter(|row| row.pid != 0)
}

/// `0100007F:1F90`: the address as words in host byte order (little-endian here), the port in plain hex.
fn parse_local(text: &str) -> Option<(IpAddr, u16)> {
    let (addr, port) = text.split_once(':')?;
    let port = u16::from_str_radix(port, 16).ok()?;
    Some((parse_addr(addr)?, port))
}

fn parse_addr(hex: &str) -> Option<IpAddr> {
    match hex.len() {
        8 => Some(IpAddr::V4(Ipv4Addr::from(word(hex)?.to_le_bytes()))),
        32 => {
            let mut raw = [0u8; 16];
            for (i, chunk) in raw.chunks_mut(4).enumerate() {
                chunk.copy_from_slice(&word(hex.get(i * 8..i * 8 + 8)?)?.to_le_bytes());
            }
            Some(IpAddr::V6(Ipv6Addr::from(raw)))
        }
        _ => None,
    }
}

fn word(hex: &str) -> Option<u32> {
    u32::from_str_radix(hex, 16).ok()
}

/// The first process with a descriptor `socket:[inode]`. A process that left or that we may not read is skipped.
fn pid_of_inode(root: &Path, inode: u64) -> Option<u32> {
    let wanted = format!("socket:[{inode}]");
    let processes = fs::read_dir(root).ok()?;
    processes
        .filter_map(Result::ok)
        .filter_map(|entry| {
            Some((
                entry.file_name().to_str()?.parse::<u32>().ok()?,
                entry.path(),
            ))
        })
        .find(|(_, dir)| holds(dir, &wanted))
        .map(|(pid, _)| pid)
}

fn holds(process: &Path, wanted: &str) -> bool {
    let Ok(fds) = fs::read_dir(process.join("fd")) else {
        return false;
    };
    fds.filter_map(Result::ok)
        .filter_map(|fd| fs::read_link(fd.path()).ok())
        .any(|target| target.to_str() == Some(wanted))
}

/// The path of the executable; the kernel adds ` (deleted)` when the file was replaced after the start.
fn exe_of(root: &Path, pid: u32) -> Option<String> {
    let link = fs::read_link(root.join(pid.to_string()).join("exe")).ok()?;
    let path = link.to_str()?;
    Some(path.strip_suffix(" (deleted)").unwrap_or(path).to_string())
}

#[cfg(test)]
#[path = "linux_table_tests.rs"]
mod linux_table_tests;
