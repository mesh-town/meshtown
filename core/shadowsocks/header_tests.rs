use super::*;
use crate::proxy::socks5::Target;
use crate::shadowsocks::test_util::*;

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn fixture_request_decodes() {
    let request = fixture_request();
    let (_, _, fixed, request) = open_request(&[FIXTURE_PSK], &request).unwrap();
    assert_eq!(fixed.kind, 0);
    assert_eq!(request.target, domain("localhost"));
    assert_eq!(request.port, 18099);
    assert!(request.payload.starts_with(b"GET /hello.txt"));
}

#[test]
fn fixture_response_decodes() {
    let response = fixture_response();
    let request_salt = salt_of(&fixture_request());
    let (fixed, data) = open_response(&FIXTURE_PSK, &response, &request_salt).unwrap();
    assert_eq!(fixed.kind, 1);
    assert!(contains(&data, b"hello from fixture"));
    let other = [7u8; SALT_LEN];
    let err = open_response(&FIXTURE_PSK, &response, &other).unwrap_err();
    assert_eq!(err, SsError::SaltMismatch);
}

#[test]
fn own_request_and_response_round_trip() {
    let salt = [3u8; SALT_LEN];
    let target = Target::Ip("192.0.2.7".parse().unwrap());
    let header = encode_request_header(&target, 443, 20, b"hello").unwrap();
    let stream = build_request(&FIXTURE_PSK, &salt, 1000, &header);
    let (_, _, fixed, request) = open_request(&[FIXTURE_PSK], &stream).unwrap();
    assert_eq!(fixed.timestamp, 1000);
    assert_eq!((request.target, request.port), (target, 443));
    assert_eq!(request.payload, b"hello");
    let response = build_response(&FIXTURE_PSK, &[9u8; SALT_LEN], &salt, 1001, b"world");
    let (fixed, data) = open_response(&FIXTURE_PSK, &response, &salt).unwrap();
    assert_eq!((fixed.timestamp, data), (1001, b"world".to_vec()));
}

#[test]
fn ipv6_and_name_round_trip() {
    for target in [
        Target::Ip("2001:db8::1".parse().unwrap()),
        domain("example.org"),
    ] {
        let header = encode_request_header(&target, 80, 0, b"x").unwrap();
        assert_eq!(parse_request_header(&header).unwrap().target, target);
    }
}

#[test]
fn request_type_one_refused() {
    let mut plain = encode_fixed_request(5, 9);
    plain[0] = 1;
    assert_eq!(parse_fixed_request(&plain), Err(SsError::WrongType));
}

#[test]
fn padding_over_900_refused() {
    let target = domain("a.b");
    assert_eq!(
        encode_request_header(&target, 1, 901, b"x"),
        Err(SsError::PaddingTooLong)
    );
    let mut header = vec![1, 1, 2, 3, 4, 0, 80];
    header.extend_from_slice(&901u16.to_be_bytes());
    header.extend_from_slice(&[0u8; 950]);
    assert_eq!(parse_request_header(&header), Err(SsError::PaddingTooLong));
}

#[test]
fn truncated_header_is_error() {
    let request = fixture_request();
    assert_eq!(parse_request_header(&[3, 9, b'a']), Err(SsError::Truncated));
    assert_eq!(parse_request_header(&[1, 1, 2]), Err(SsError::Truncated));
    assert_eq!(
        parse_request_header(&[1, 1, 2, 3, 4, 0, 80, 0]),
        Err(SsError::Truncated)
    );
    let cut = &request[..request.len() - 5];
    assert_eq!(
        open_request(&[FIXTURE_PSK], cut).unwrap_err(),
        SsError::Truncated
    );
}

#[test]
fn no_payload_and_no_padding_refused() {
    let header = [1, 1, 2, 3, 4, 0, 80, 0, 0];
    assert_eq!(parse_request_header(&header), Err(SsError::EmptyHeader));
    assert_eq!(
        encode_request_header(&domain("a.b"), 1, 0, b""),
        Err(SsError::EmptyHeader)
    );
}

#[test]
fn padding_past_header_chunk_refused() {
    let mut header = vec![1, 1, 2, 3, 4, 0, 80, 0, 10];
    header.extend_from_slice(&[0u8; 5]);
    assert_eq!(
        parse_request_header(&header),
        Err(SsError::PaddingPastChunk)
    );
}

#[test]
fn response_type_zero_refused() {
    let salt = [3u8; SALT_LEN];
    let mut plain = encode_fixed_response(5, &salt, 9);
    plain[0] = 0;
    assert_eq!(parse_fixed_response(&plain, &salt), Err(SsError::WrongType));
}

#[test]
fn unknown_address_type_refused() {
    assert_eq!(
        parse_request_header(&[2, 0, 80, 0, 0, b'x']),
        Err(SsError::BadAddress)
    );
}

#[test]
fn fixed_header_wrong_size_is_error() {
    assert_eq!(parse_fixed_request(&[0u8; 10]), Err(SsError::Truncated));
    let err = parse_fixed_response(&[1u8; 26], &[0u8; SALT_LEN]);
    assert_eq!(err, Err(SsError::Truncated));
}

#[test]
fn long_name_refused() {
    let target = domain(&"a".repeat(256));
    assert_eq!(
        encode_request_header(&target, 80, 0, b"x"),
        Err(SsError::BadAddress)
    );
}
