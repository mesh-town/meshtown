use super::*;

#[test]
fn a_reply_is_the_version_and_the_code() {
    let codes = [
        CODE_OK,
        CODE_REFUSED,
        CODE_NO_LOG,
        CODE_BAD_REQUEST,
        CODE_BUSY,
    ];
    assert_eq!(codes, [0, 1, 3, 6, 7]);
    for code in codes {
        assert_eq!(encode_reply(code), [1, code]);
    }
}
