//! Tests of the site request frame (version 3) and of the older versions beside it.

use super::*;
use crate::ports_sharing::types::Proto;

fn site(name: &str, port: u16) -> SiteRequest {
    SiteRequest {
        name: name.into(),
        port,
    }
}

#[test]
fn site_frame_round_trips() {
    let req = site("wiki.corp.example", 443);
    let frame = encode_site_request(&req);
    assert_eq!(&frame[..4], [3, 0x01, 0xBB, 17]);
    assert_eq!(&frame[4..], b"wiki.corp.example");
    assert_eq!(parse_site_request(&frame).unwrap(), req);
}

#[test]
fn site_name_is_read_in_its_stored_form() {
    let frame = encode_site_request(&site("Stand.Corp.", 80));
    assert_eq!(parse_site_request(&frame).unwrap(), site("stand.corp", 80));
}

#[test]
fn bad_site_frames_are_errors() {
    let ok = encode_site_request(&site("stand", 80));
    let mut cases: Vec<Vec<u8>> = vec![
        vec![],
        vec![3, 0, 80],
        vec![3, 0, 80, 0],
        vec![3, 0, 0, 5, b's', b't', b'a', b'n', b'd'],
        ok[..ok.len() - 1].to_vec(),
        [&ok[..], b"x"].concat(),
        [&[3, 0, 80, 254][..], &[b'a'; 254]].concat(),
        [&[3, 0, 80, 4][..], b"a/b."].concat(),
        [&[3, 0, 80, 4][..], b"\xff\xfeab"].concat(),
        [&[3, 0, 80, 9][..], b"localhost"].concat(),
        [&[3, 0, 80, 7][..], b"1.2.3.4"].concat(),
    ];
    cases.push([&[1, 0, 80, 5][..], b"stand"].concat());
    for frame in cases {
        assert!(parse_site_request(&frame).is_err(), "{frame:?}");
    }
}

#[test]
fn name_of_253_bytes_parses_and_254_does_not() {
    let name = [
        "a".repeat(63),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(61),
    ]
    .join(".");
    assert_eq!(name.len(), MAX_SITE_NAME_BYTES);
    assert_eq!(
        parse_site_request(&encode_site_request(&site(&name, 80)))
            .unwrap()
            .name,
        name
    );
    let long = [&[3, 0, 80, 254][..], format!("{name}.").as_bytes()].concat();
    assert!(parse_site_request(&long).is_err());
}

#[test]
fn old_versions_still_parse() {
    let tcp = PortRequest {
        proto: Proto::Tcp,
        port: 8080,
    };
    assert_eq!(encode_port_request(tcp), [1, 0x1F, 0x90]);
    assert_eq!(parse_port_request(&[1, 0x1F, 0x90]).unwrap(), tcp);
    let udp = PortRequest {
        proto: Proto::Udp,
        port: 53,
    };
    assert_eq!(encode_port_request(udp), [2, 1, 0, 53]);
    assert_eq!(parse_port_request(&[2, 1, 0, 53]).unwrap(), udp);
    assert_eq!(request_tail_len(&[1, 0, 1]), 0);
    assert_eq!(request_tail_len(&[2, 0, 1]), 1);
    assert_eq!(request_tail_len(&[3, 0, 1]), 0);
}

#[test]
fn a_site_frame_is_not_a_port_request() {
    let frame = encode_site_request(&site("stand", 80));
    assert!(parse_port_request(&frame).is_err());
    assert!(parse_port_request(&frame[..3]).is_err());
}
