use super::*;
use crate::{ArgDns, Args, virtual_dns_of};
use std::str::FromStr;

fn pool(text: &str) -> IpCidr {
    IpCidr::from_str(text).unwrap()
}

fn args_with(dns: ArgDns, range: IpCidr) -> Args {
    let mut args = Args::default();
    args.dns = dns;
    args.virtual_dns_pool = range;
    args
}

/// Everything that touches the process-wide table is in this one test (the tests run in parallel).
#[tokio::test]
async fn two_runs_share_the_table() {
    let _guard = crate::SHARED_TABLE_TEST_LOCK.lock().await;
    let range = pool("198.19.64.0/24");
    let args = args_with(ArgDns::Virtual, range);
    let first = virtual_dns_of(&args).unwrap();
    let ip = first.lock().await.find_or_allocate_ip("example.test".into()).unwrap();
    let second = virtual_dns_of(&args).unwrap();
    assert!(Arc::ptr_eq(&first, &second), "one table per process");
    let again = second.lock().await.find_or_allocate_ip("example.test".into()).unwrap();
    assert_eq!(ip, again, "the second run keeps the address of the first");
    assert!(virtual_dns_of(&args_with(ArgDns::Direct, range)).is_none());
    let other = pool("198.19.99.0/24");
    let third = virtual_dns_of(&args_with(ArgDns::Virtual, other)).unwrap();
    assert!(!Arc::ptr_eq(&first, &third), "another pool, another table");
    let got = third.lock().await.find_or_allocate_ip("example.test".into()).unwrap();
    assert!(got > other.first_address() && got < other.last_address());
}

#[test]
fn virtual_dns_starts_are_random() {
    let range = pool("198.18.0.0/15");
    let starts: std::collections::HashSet<IpAddr> = (0..16).map(|_| VirtualDns::new(range).next_addr).collect();
    assert!(starts.len() >= 2, "{starts:?}");
}

#[test]
fn virtual_dns_start_is_inside_the_pool() {
    let range = pool("198.19.65.0/24");
    let (network, broadcast) = (range.first_address(), range.last_address());
    for offset in [0, 1, 253, 254, 255, 1_000_003, u128::MAX] {
        let start = VirtualDns::starting_at(range, offset).next_addr;
        assert!(start > network && start < broadcast, "{start} for {offset}");
    }
    let random = VirtualDns::new(range).next_addr;
    assert!(random > network && random < broadcast, "{random}");

    // The end of the pool: the start is set by hand, the wrap-around skips the network address.
    let end = pool("198.19.66.0/24");
    let mut table = VirtualDns::starting_at(end, 252);
    assert_eq!(table.next_addr, IpAddr::V4(Ipv4Addr::new(198, 19, 66, 253)));
    let got: Vec<IpAddr> = ["a.test", "b.test", "c.test"]
        .iter()
        .map(|n| table.find_or_allocate_ip(n.to_string()).unwrap())
        .collect();
    let want = [253, 254, 1].map(|d| IpAddr::V4(Ipv4Addr::new(198, 19, 66, d)));
    assert_eq!(got, want);
}
