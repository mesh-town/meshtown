use super::*;
use crate::shadowsocks::test_util::*;

fn sealed_fixed() -> ([u8; SALT_LEN], Vec<u8>) {
    let salt = salt_of(&fixture_request());
    (
        salt,
        fixture_request()[SALT_LEN..SALT_LEN + SEALED_FIXED_REQUEST].to_vec(),
    )
}

#[test]
fn find_key_picks_right_index() {
    let (salt, sealed) = sealed_fixed();
    let keys = [[9u8; KEY_LEN], FIXTURE_PSK];
    let (index, _, fixed) = find_key(&keys, &salt, &sealed).unwrap();
    assert_eq!(index, 1);
    assert_eq!(fixed.kind, 0);
}

#[test]
fn find_key_none_for_wrong_keys() {
    let (salt, sealed) = sealed_fixed();
    assert!(find_key(&[[9u8; KEY_LEN], [8u8; KEY_LEN]], &salt, &sealed).is_none());
    assert!(find_key(&[FIXTURE_PSK], &salt, &sealed[..10]).is_none());
}
