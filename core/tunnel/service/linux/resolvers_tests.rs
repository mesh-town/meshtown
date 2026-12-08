use super::*;

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap()
}

#[test]
fn parses_nameserver_lines() {
    let text = "# comment\n; other\nnameserver 192.0.2.1\n  nameserver   2001:db8::1  \n\
        nameserver 192.0.2.2 # tail\nnameserver foo\nnameserver\nsearch lan\n\
        nameserver fe80::1%eth0\nnameservers 192.0.2.9\n";
    assert_eq!(
        parse_nameservers(text),
        [
            ip("192.0.2.1"),
            ip("2001:db8::1"),
            ip("192.0.2.2"),
            ip("fe80::1")
        ]
    );
}

#[test]
fn merge_joins_files_without_repeats() {
    let a = Some("nameserver 127.0.0.53\n".to_string());
    let b = Some("nameserver 192.0.2.1\nnameserver 127.0.0.53\n".to_string());
    assert_eq!(
        merge(&[a, None, b]),
        Some(vec![ip("127.0.0.53"), ip("192.0.2.1")])
    );
}

#[test]
fn merge_without_servers_is_unknown() {
    assert_eq!(merge(&[None, None]), None);
    assert_eq!(merge(&[Some("search lan\n".to_string())]), None);
}

#[test]
fn trailing_comment_without_space_is_dropped() {
    let text = "nameserver 192.0.2.3#tail\nnameserver 192.0.2.4;tail\n";
    assert_eq!(parse_nameservers(text), [ip("192.0.2.3"), ip("192.0.2.4")]);
}

#[test]
fn tunnel_gateway_is_dropped() {
    let text = Some("# tun2proxy\nnameserver 10.0.0.1\n".to_string());
    assert_eq!(merge(&[text]), None);
    let both = Some("nameserver 10.0.0.1\n".to_string());
    let other = Some("nameserver 192.0.2.1\n".to_string());
    assert_eq!(merge(&[both, other]), Some(vec![ip("192.0.2.1")]));
}

#[test]
fn router_at_tunnel_address_stays() {
    let text = Some("nameserver 10.0.0.1\nnameserver 192.0.2.1\n".to_string());
    assert_eq!(merge(&[text]), Some(vec![ip("10.0.0.1"), ip("192.0.2.1")]));
}
