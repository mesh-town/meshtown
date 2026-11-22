use super::parse_text;
use crate::config::config_file::render_config_file;
use crate::transport::net::NodeSecret;

#[test]
fn legacy_full_tunnel_key_is_dropped_silently() {
    // given: a file of an older version with the placeholder section
    let text =
        r#"{"config": {"version": 1, "socks": {"port": 2345}, "full_tunnel": {"enabled": false}}}"#;
    // when
    let p = parse_text(text).expect("parsed");
    // then: neither unknown nor retired, no error, and the next write has no such key
    assert!(p.unknown_paths.is_empty(), "{:?}", p.unknown_paths);
    assert!(p.retired_paths.is_empty(), "{:?}", p.retired_paths);
    assert!(p.field_errors.is_empty());
    assert_eq!(
        p.settings.process.socks_port, 2345,
        "the neighbouring field is read as it was"
    );
    let secret = NodeSecret::from_bytes(&[7; 32]);
    assert!(!render_config_file(1, 0, &secret, &p.settings).contains("full_tunnel"));
}
