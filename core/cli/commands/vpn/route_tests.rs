use super::*;

fn out(text: &str) -> Result<String, String> {
    Ok(text.to_string())
}

#[test]
fn default_route_refused() {
    assert!(!stays_outside(out(
        "default via 192.168.1.1 dev eth0 src 192.168.1.5\n"
    )));
    assert!(!stays_outside(out("0.0.0.0/0 via 10.0.0.1 dev eth0\n")));
}

#[test]
fn half_route_refused() {
    assert!(!stays_outside(out("0.0.0.0/1 dev tun0\n")));
    assert!(!stays_outside(out("128.0.0.0/1 dev tun0\n")));
}

#[test]
fn lan_route_allowed() {
    assert!(stays_outside(out(
        "192.168.1.0/24 dev eth0 proto kernel scope link src 192.168.1.5\n"
    )));
    assert!(stays_outside(out("10.1.2.3 via 10.0.0.1 dev eth0\n")));
}

#[test]
fn loopback_allowed() {
    assert!(stays_outside(out("local 127.0.0.1 dev lo src 127.0.0.1\n")));
}

#[test]
fn ip_failure_refused() {
    assert!(!stays_outside(Err(
        "RTNETLINK answers: Network is unreachable".into()
    )));
}

#[test]
fn empty_output_refused() {
    assert!(!stays_outside(out("")));
    assert!(!stays_outside(out("\n")));
    assert!(!stays_outside(out("unreachable 10.0.0.1\n")));
}

#[test]
fn mapped_and_zoned_address_cleaned() {
    assert_eq!(
        clean_address("::ffff:192.168.1.7"),
        Some("192.168.1.7".parse().unwrap())
    );
    assert_eq!(
        clean_address("fe80::1%eth0"),
        Some("fe80::1".parse().unwrap())
    );
    assert_eq!(clean_address("not an address"), None);
}

#[test]
fn ipv6_default_refused() {
    assert!(!stays_outside(out("::/0 via fe80::1 dev eth0\n")));
    assert!(!stays_outside(out("::/1 dev tun0\n")));
    assert!(!stays_outside(out("8000::/1 dev tun0\n")));
    assert!(stays_outside(out("fd00::/64 dev eth0\n")));
}

#[test]
fn route_asks_ip_with_the_client() {
    let client: IpAddr = "192.168.1.9".parse().unwrap();
    let mut seen = Vec::new();
    let outside = route_is_outside(client, |args| {
        seen = args.to_vec();
        Ok("192.168.1.0/24 dev eth0\n".to_string())
    });
    assert!(outside);
    assert_eq!(seen, ["route", "get", "fibmatch", "192.168.1.9"]);
}
