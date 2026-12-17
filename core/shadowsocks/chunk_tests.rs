use super::*;
use crate::shadowsocks::test_util::*;
use crate::shadowsocks::{session_key, SessionCipher, SsError, SALT_LEN, TAG_LEN};

fn pair() -> (SessionCipher, SessionCipher) {
    let key = session_key(&FIXTURE_PSK, &[1u8; SALT_LEN]);
    (SessionCipher::new(&key), SessionCipher::new(&key))
}

#[test]
fn chunks_round_trip() {
    let (mut send, mut recv) = pair();
    let sealed = seal_chunk(&mut send, b"some data").unwrap();
    let (len_part, payload_part) = sealed.split_at(SEALED_LEN_SIZE);
    let len = open_length(&mut recv, len_part).unwrap();
    assert_eq!(payload_part.len(), len + TAG_LEN);
    assert_eq!(open_payload(&mut recv, payload_part).unwrap(), b"some data");
}

#[test]
fn tampered_byte_fails() {
    let (mut send, mut recv) = pair();
    let mut sealed = seal_chunk(&mut send, b"some data").unwrap();
    sealed[SEALED_LEN_SIZE + 2] ^= 1;
    let len = open_length(&mut recv, &sealed[..SEALED_LEN_SIZE]).unwrap();
    assert_eq!(len, 9);
    let err = open_payload(&mut recv, &sealed[SEALED_LEN_SIZE..]).unwrap_err();
    assert_eq!(err, SsError::Decrypt);
}

#[test]
fn same_chunk_twice_fails() {
    let (mut send, mut recv) = pair();
    let sealed = seal_chunk(&mut send, b"some data").unwrap();
    let length_chunk = &sealed[..SEALED_LEN_SIZE];
    assert!(open_length(&mut recv, length_chunk).is_ok());
    assert!(open_length(&mut recv, length_chunk).is_err());
}

#[test]
fn oversized_chunk_refused() {
    let (mut send, _) = pair();
    let data = vec![0u8; MAX_CHUNK_DATA + 1];
    assert_eq!(seal_chunk(&mut send, &data), Err(SsError::TooLarge));
}
