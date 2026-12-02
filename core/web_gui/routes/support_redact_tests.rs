//! Tests of `redact`: one per secret format, and text without a secret stays as it is.

use super::{redact, MASK};

const ROOT: &str = "5jfgyy7ctrjavpxvkb5rglwf7gkuo5vox27hxescd3vgsfcg2iwa";
const GROUP: &str = "0123456789abcdefghjkm";
const RAW: &str = "mesh2-3lzabdyowamq5nn6glcv5gwzecclktknbnl3lutynrtzgpco73toustmmprjyuqkx32va6ytf3c7tfkho2xl5pt3sjbb52tjcrdnela";
const TOKEN: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ0123456789ABCDEFGHJK";

#[test]
fn invite_code_is_masked() {
    let out = redact("joining mesh-invite2-MFRGGZDFMZTWQ2LK now", "");
    assert_eq!(out, format!("joining {MASK} now"));
}

#[test]
fn old_invite_code_is_masked() {
    assert_eq!(redact("x mesh-invite1-abcdefgh", ""), format!("x {MASK}"));
}

#[test]
fn raw_key_is_masked_and_label_stays() {
    let out = redact(&format!("key work--{RAW}!"), "");
    assert_eq!(out, format!("key work--{MASK}!"));
}

#[test]
fn words_key_is_masked_and_label_stays() {
    let out = redact(&format!("key work--abacus-abdomen-{GROUP}-{ROOT}."), "");
    assert_eq!(out, format!("key work--{MASK}."));
}

#[test]
fn words_key_without_label_is_masked() {
    let out = redact(&format!("abacus-abdomen-{GROUP}-{ROOT}"), "");
    assert_eq!(out, MASK);
}

#[test]
fn live_page_token_is_masked() {
    assert_eq!(
        redact("t=abc123 and abc123", "abc123"),
        format!("t={MASK} and {MASK}")
    );
}

#[test]
fn token_shaped_run_is_masked() {
    assert_eq!(
        redact(&format!("saw {TOKEN} here"), ""),
        format!("saw {MASK} here")
    );
}

#[test]
fn token_param_value_is_masked() {
    assert_eq!(
        redact("GET /?token=abc-1&x=2", ""),
        format!("GET /?token={MASK}&x=2")
    );
}

#[test]
fn text_without_a_secret_is_unchanged() {
    let text = format!("+  1.0s [node] peer {ROOT} up, mesh2-short, a-b-c, ID ok\n");
    assert_eq!(redact(&text, "tok"), text);
}

#[test]
fn uppercase_invite_code_is_masked() {
    assert_eq!(redact("x MESH-INVITE2-ABCDEFGH", ""), format!("x {MASK}"));
}

#[test]
fn legacy_key_is_masked() {
    let out = redact(&format!("key mesh1-{}", &RAW[6..]), "");
    assert_eq!(out, format!("key {MASK}"));
}
