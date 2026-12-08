use std::net::IpAddr;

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
fn an_error_from_scutil_is_silent() {
    assert_eq!(look_of(Err(anyhow::anyhow!("scutil failed"))), Look::Silent);
}

#[test]
fn a_dictionary_without_a_primary_interface_is_down() {
    assert_eq!(look_of(Ok("  No such key\n".to_string())), Look::Down);
    let no_router = "<dictionary> {\n  PrimaryInterface : en0\n}\n";
    assert_eq!(look_of(Ok(no_router.to_string())), Look::Down);
    assert!(matches!(look_of(Ok(SHOWN.to_string())), Look::Net(_)));
}
