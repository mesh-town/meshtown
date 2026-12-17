//! The `shadowsocks.*` fields: defaults, values read back, refused values.

use crate::config::config_file::{parse_text, ParsedConfigFile};

fn parse(body: &str) -> ParsedConfigFile {
    parse_text(&format!(r#"{{"config":{{"version":1{body}}}}}"#)).expect("parsing")
}

#[test]
fn shadowsocks_defaults() {
    let p = parse("");
    assert!(!p.settings.process.shadowsocks_enabled);
    assert_eq!(p.settings.process.shadowsocks_port, 8388);
    assert_eq!(p.settings.process.shadowsocks_endpoint, "");
    assert_eq!(p.field_errors, vec![]);
}

#[test]
fn shadowsocks_values_are_read_back() {
    let p = parse(r#","shadowsocks":{"enabled":true,"port":9000,"endpoint":"ss.example.net:443"}"#);
    assert!(p.settings.process.shadowsocks_enabled);
    assert_eq!(p.settings.process.shadowsocks_port, 9000);
    assert_eq!(
        p.settings.process.shadowsocks_endpoint,
        "ss.example.net:443"
    );
    assert_eq!(p.field_errors, vec![]);
    assert!(p.unknown_paths.is_empty(), "{:?}", p.unknown_paths);
}

#[test]
fn shadowsocks_port_80_is_refused() {
    let p = parse(r#","shadowsocks":{"port":80}"#);
    assert_eq!(p.settings.process.shadowsocks_port, 8388);
    assert_eq!(p.field_errors.len(), 1, "{:?}", p.field_errors);
}

#[test]
fn shadowsocks_endpoint_checks_host_and_port() {
    for good in ["1.2.3.4:8388", "host-1.example.net:1", "[::1]:8388"] {
        let p = parse(&format!(r#","shadowsocks":{{"endpoint":"{good}"}}"#));
        assert_eq!(p.field_errors, vec![], "{good}");
    }
    for bad in ["host", "host:0", "host:99999", ":80", "a b:80", "::1:80"] {
        let p = parse(&format!(r#","shadowsocks":{{"endpoint":"{bad}"}}"#));
        assert_eq!(p.field_errors.len(), 1, "{bad}");
        assert_eq!(p.settings.process.shadowsocks_endpoint, "", "{bad}");
    }
    for (given, want) in [("", ""), (" host:80 ", "host:80")] {
        let p = parse(&format!(r#","shadowsocks":{{"endpoint":"{given}"}}"#));
        assert_eq!(p.field_errors, vec![], "{given:?}");
        assert_eq!(p.settings.process.shadowsocks_endpoint, want, "{given:?}");
    }
    let too_long = format!("{}:80", "a".repeat(254));
    for bad in ["[zz]:80", "[1.2.3.4]:80", too_long.as_str()] {
        let p = parse(&format!(r#","shadowsocks":{{"endpoint":"{bad}"}}"#));
        assert_eq!(p.field_errors.len(), 1, "{bad}");
        assert_eq!(p.settings.process.shadowsocks_endpoint, "", "{bad}");
    }
}
