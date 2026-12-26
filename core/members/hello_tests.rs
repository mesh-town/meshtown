//! Tests of the `hello` text (`hello.rs`): the written text gives its author back, other messages give none.

use super::*;
use crate::transport::net::contract::pid;

#[test]
fn text_and_author_agree() {
    for seed in [1, 2, 7] {
        let id = pid(seed);
        let text = hello_text(id, u64::from(seed) * 100);
        assert_eq!(
            hello_author(text.as_bytes()),
            Some(short_peer_id(&id)),
            "{text}"
        );
    }
}

#[test]
fn foreign_text_has_no_author() {
    let foreign: [&[u8]; 9] = [
        b"",
        b"\xff\xfe",
        b"hello from 0123456789",
        b"hello from 012345678 #1",
        b"hello from 0123456789a #1",
        b"hello from 012345678g #1",
        b"hello from 012345678A #1",
        b"hello from 0123456789 #",
        b"hello from 0123456789 #1x",
    ];
    for msg in foreign {
        assert_eq!(hello_author(msg), None, "{}", String::from_utf8_lossy(msg));
    }
}
