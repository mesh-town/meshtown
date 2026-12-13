//! Tests of the site entry key and value.

use super::*;
use crate::transport::net::PeerId;

fn peer(n: u8) -> PeerId {
    crate::transport::net::NodeSecret::from_bytes(&[n; 32]).peer_id()
}

fn record(ports: Vec<u16>, audience: Audience) -> SiteRecord {
    SiteRecord {
        v: SITE_RECORD_VERSION,
        ports,
        audience,
    }
}

#[test]
fn site_key_round_trips() {
    for name in ["stand", "wiki.corp.example", "a-b.c1"] {
        let key = site_key(name);
        assert_eq!(key, format!("site/{name}/").into_bytes());
        assert_eq!(site_from_key(&key).as_deref(), Some(name));
    }
}

#[test]
fn foreign_keys_are_not_sites() {
    let keys: [&[u8]; 9] = [
        b"site/a/b/",
        b"site/a",
        b"site//",
        b"site/A/",
        b"site/a./",
        b"site/10.0.0.1/",
        b"port/tcp/80/",
        b"site/localhost/",
        &[b's', b'i', b't', b'e', b'/', 0xFF, b'/'],
    ];
    for key in keys {
        assert_eq!(site_from_key(key), None, "{key:?}");
    }
}

#[test]
fn record_round_trips() {
    let r = record(vec![443, 80], Audience::Nodes(vec![peer(1), peer(2)]));
    assert_eq!(decode_site_record(&encode_site_record(&r)), Some(r));
}

#[test]
fn site_record_unknown_version_is_skipped() {
    let mut r = record(vec![80], Audience::All);
    r.v = 2;
    assert_eq!(decode_site_record(&encode_site_record(&r)), None);
    r.v = 0;
    assert_eq!(decode_site_record(&encode_site_record(&r)), None);
}

#[test]
fn bad_records_are_skipped() {
    let many: Vec<u16> = (1..=17).collect();
    let bad = [
        record(vec![], Audience::All),
        record(many, Audience::All),
        record(vec![0], Audience::All),
        record(vec![80, 80], Audience::All),
        record(vec![80], Audience::Nodes(vec![peer(1); 65])),
    ];
    for r in bad {
        assert_eq!(decode_site_record(&encode_site_record(&r)), None, "{r:?}");
    }
    assert_eq!(decode_site_record(&[1, 1]), None);
    assert_eq!(decode_site_record(&[]), None);
}

#[test]
fn max_audience_fits_replica_value() {
    let ids: Vec<PeerId> = (0u8..64).map(peer).collect();
    let r = record((1..=16).map(|p| p * 4000).collect(), Audience::Nodes(ids));
    let bytes = encode_site_record(&r);
    assert!(bytes.len() < 4096, "{}", bytes.len());
    assert_eq!(decode_site_record(&bytes), Some(r));
}

#[test]
fn record_with_extra_bytes_at_the_end_is_read() {
    let r = record(vec![80, 443], Audience::All);
    let mut bytes = encode_site_record(&r);
    bytes.extend_from_slice(&[7, 7]);
    assert_eq!(decode_site_record(&bytes), Some(r));
}
