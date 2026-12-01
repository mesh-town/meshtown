use super::*;
use std::time::Instant;

const SCUTIL: &str = "DNS configuration

resolver #1
  nameserver[0] : 203.0.113.53
  nameserver[1] : 2001:db8::53
  nameserver[2] : fe80::1%en0
  nameserver[3] : 192.168.1.1
  if_index : 11 (en0)
  flags    : Request A records
  reach    : 0x00020002 (Reachable,Directly Reachable Address)

resolver #2
  domain   : local
  options  : mdns
  timeout  : 5
  flags    : Request A records
  reach    : 0x00000000 (Not Reachable)
  order    : 300000

DNS configuration (for scoped queries)

resolver #1
  nameserver[0] : 203.0.113.53
  if_index : 11 (en0)
  flags    : Scoped, Request A records
";

fn ips(list: &[&str]) -> Vec<IpAddr> {
    list.iter().map(|a| a.parse().unwrap()).collect()
}

#[test]
fn parse_resolvers_reads_every_nameserver() {
    assert_eq!(
        parse_resolvers(SCUTIL),
        Some(ips(&["203.0.113.53", "2001:db8::53"]))
    );
    assert_eq!(parse_resolvers("  nameserver[0] : not-an-ip\n"), None);
    assert_eq!(parse_resolvers(""), None);
}

#[test]
fn parse_resolvers_of_local_only_is_empty() {
    let text = "resolver #1\n  nameserver[0] : 192.168.1.1\n  nameserver[1] : fe80::1%en0\n";
    assert_eq!(parse_resolvers(text), Some(Vec::new()));
}

#[test]
fn parse_resolvers_with_loopback_is_unknown() {
    for text in [
        "  nameserver[0] : 127.0.0.1\n",
        "  nameserver[0] : ::1\n",
        "  nameserver[0] : 203.0.113.53\n  nameserver[1] : 127.0.0.1\n",
    ] {
        assert_eq!(parse_resolvers(text), None, "{text}");
    }
}

#[test]
fn silent_scutil_is_an_error_in_time() {
    let start = Instant::now();
    let found = resolvers_with("/bin/sleep", &["5"], Duration::from_millis(300));
    assert!(found.is_err());
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn failed_scutil_is_an_error() {
    let found = resolvers_with(
        "/bin/sh",
        &["-c", "echo '  nameserver[0] : 203.0.113.53'; exit 1"],
        Duration::from_secs(2),
    );
    assert!(found.is_err());
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "needs a Mac with a DNS configuration"]
fn system_resolvers_answer_on_this_mac() {
    assert!(system_resolvers().is_ok());
}
