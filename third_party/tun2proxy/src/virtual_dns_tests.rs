use super::*;
use std::str::FromStr;

fn pool(text: &str) -> IpCidr {
    IpCidr::from_str(text).unwrap()
}

#[tokio::test]
async fn virtual_dns_survives_a_second_run() {
    let range = pool("198.19.64.0/24");
    let first = shared(range);
    let ip = first.lock().await.find_or_allocate_ip("example.test".into()).unwrap();
    let second = shared(range);
    assert!(Arc::ptr_eq(&first, &second), "one table per process");
    let again = second.lock().await.find_or_allocate_ip("example.test".into()).unwrap();
    assert_eq!(ip, again);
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
