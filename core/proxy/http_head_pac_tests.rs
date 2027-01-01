//! Tests of `http_head.rs`: the proxy auto-config file request.

use super::*;

#[test]
fn get_proxy_pac_is_pac_not_proxy() {
    // given
    let raw = b"GET /proxy.pac HTTP/1.1\r\nHost: 127.0.0.1:1080\r\n\r\n";
    // when
    let ask = parse_pac(raw);
    // then
    assert_eq!(ask, PacRequest { head_only: false });
}

#[test]
fn head_proxy_pac_is_head_only() {
    let ask = parse_pac(b"HEAD /proxy.pac HTTP/1.1\r\nHost: 127.0.0.1:1080\r\n\r\n");
    assert_eq!(ask, PacRequest { head_only: true });
}

#[test]
fn other_origin_path_is_still_origin_form_error() {
    let res = parse_head(b"GET / HTTP/1.1\r\nHost: 127.0.0.1:1080\r\n\r\n");
    assert!(
        matches!(res, Err(HeadError::OriginForm)),
        "expected Err(OriginForm)"
    );
}

#[test]
fn unfinished_pac_head_needs_more_bytes() {
    let res = parse_head(b"GET /proxy.pac HTTP/1.1\r\nHost: 127.0.0.1:1080\r\n");
    assert!(matches!(res, Ok(None)), "expected Ok(None)");
}

#[test]
fn absolute_form_pac_is_proxied() {
    // given: browsers fetch the PAC bypassing the proxy, so an absolute URI is ordinary proxying.
    let raw = b"GET http://127.0.0.1:1080/proxy.pac HTTP/1.1\r\nHost: 127.0.0.1:1080\r\n\r\n";
    // when
    let ask = parse_ok(raw);
    // then
    assert_eq!(ask.target, Target::Ip(Ipv4Addr::new(127, 0, 0, 1).into()));
    assert_eq!(ask.port, 1080);
    assert!(
        head_text(&ask).starts_with("GET /proxy.pac HTTP/1.1\r\n"),
        "upstream head: {}",
        head_text(&ask)
    );
}

/// A PAC request with the given header lines.
fn pac_request_with(headers: &str) -> Vec<u8> {
    format!("GET /proxy.pac HTTP/1.1\r\n{headers}\r\n").into_bytes()
}

#[test]
fn pac_with_another_host_name_is_refused() {
    for headers in [
        "Host: site.example\r\n",
        "host: site.example:1080\r\n",
        "Host: node.meshtown\r\n",
        "Host: router.lan\r\n",
        "Host: \r\n",
        "Host: 127.0.0.1\r\nHost: 127.0.0.1\r\n",
        "Host: 127.0.0.1:x\r\n",
        "Host: ::1\r\n",
        "Host: [127.0.0.1]:1080\r\n",
        "Host: [localhost]\r\n",
        "Host: [::1\r\n",
    ] {
        let res = parse_head(&pac_request_with(headers));
        assert!(matches!(res, Err(HeadError::PacHost)), "{headers:?}");
    }
}

#[test]
fn pac_by_address_or_localhost_is_served() {
    for host in [
        "127.0.0.1:1080",
        "192.168.1.1",
        "[::1]:1080",
        "localhost:1080",
        "LOCALHOST",
    ] {
        let ask = parse_pac(&pac_request_with(&format!("Host: {host}\r\n")));
        assert_eq!(ask, PacRequest { head_only: false }, "{host}");
    }
}

#[test]
fn pac_without_a_host_is_served() {
    let ask = parse_pac(b"GET /proxy.pac HTTP/1.0\r\n\r\n");
    assert_eq!(ask, PacRequest { head_only: false });
}

#[test]
fn pac_with_a_host_that_is_not_utf8_is_refused() {
    let res = parse_head(b"GET /proxy.pac HTTP/1.1\r\nHost: \xff\r\n\r\n");
    assert!(matches!(res, Err(HeadError::PacHost)));
}
