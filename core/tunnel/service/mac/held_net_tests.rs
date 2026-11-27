use super::*;

const SHOWN: &str = "<dictionary> {\n  PrimaryInterface : en0\n  PrimaryService : 4D0C\n  Router : 192.168.1.1\n}\n";

#[test]
fn parses_primary_and_router() {
    let net = parse_primary(SHOWN).unwrap();
    assert_eq!(net.iface, "en0");
    assert_eq!(net.router, "192.168.1.1".parse::<IpAddr>().unwrap());
    assert!(parse_primary("<dictionary> {\n  Router : 192.168.1.1\n}\n").is_none());
    assert!(parse_primary("<dictionary> {\n  PrimaryInterface : en0\n}\n").is_none());
    assert!(parse_primary("  No such key\n").is_none());
}

#[test]
fn silent_command_gives_none_in_time() {
    let started = Instant::now();
    assert!(primary_with("/bin/sleep", &["5"], Duration::from_millis(300)).is_none());
    assert!(started.elapsed() < Duration::from_secs(1));
}
