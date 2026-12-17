//! Helpers shared by the protocol tests.

use super::*;
use crate::proxy::socks5::Target;

/// One-off key of the `shadowsocks-rust` fixture.
pub const FIXTURE_PSK: [u8; KEY_LEN] = [
    0x1c, 0x02, 0x52, 0x06, 0xf0, 0x51, 0x27, 0x4e, 0xe3, 0xc0, 0x06, 0xf0, 0x34, 0xf1, 0x85, 0x51,
];
pub const FIXTURE_REQUEST_HEX: &str = include_str!("fixtures/request.hex");
pub const FIXTURE_RESPONSE_HEX: &str = include_str!("fixtures/response.hex");

/// Decode a hex text. The fixtures are hex, so the repository scan does not read them as text.
pub fn from_hex(text: &str) -> Vec<u8> {
    let digits: Vec<u8> = text.bytes().filter(u8::is_ascii_hexdigit).collect();
    let value = |c: u8| (c as char).to_digit(16).unwrap() as u8;
    digits
        .chunks(2)
        .map(|p| value(p[0]) * 16 + value(p[1]))
        .collect()
}

pub fn fixture_request() -> Vec<u8> {
    from_hex(FIXTURE_REQUEST_HEX)
}

pub fn fixture_response() -> Vec<u8> {
    from_hex(FIXTURE_RESPONSE_HEX)
}

pub const SEALED_FIXED_REQUEST: usize = FIXED_REQUEST_LEN + TAG_LEN;
pub const SEALED_FIXED_RESPONSE: usize = FIXED_RESPONSE_LEN + TAG_LEN;

pub fn salt_of(stream: &[u8]) -> [u8; SALT_LEN] {
    stream[..SALT_LEN].try_into().unwrap()
}

/// Build a request stream: salt, fixed header, variable header.
pub fn build_request(
    psk: &[u8; KEY_LEN],
    salt: &[u8; SALT_LEN],
    timestamp: u64,
    header: &[u8],
) -> Vec<u8> {
    let mut cipher = SessionCipher::new(&session_key(psk, salt));
    let mut fixed = encode_fixed_request(timestamp, header.len() as u16).to_vec();
    cipher.seal(&mut fixed);
    let mut variable = header.to_vec();
    cipher.seal(&mut variable);
    [&salt[..], &fixed, &variable].concat()
}

/// Read a request stream with the key list.
pub fn open_request(
    keys: &[[u8; KEY_LEN]],
    stream: &[u8],
) -> Result<(usize, SessionCipher, Fixed, Request), SsError> {
    let end = SALT_LEN + SEALED_FIXED_REQUEST;
    let fixed_bytes = stream.get(SALT_LEN..end).ok_or(SsError::Truncated)?;
    let (index, mut cipher, fixed) =
        find_key(keys, &salt_of(stream), fixed_bytes).ok_or(SsError::Decrypt)?;
    let var_end = end + fixed.length as usize + TAG_LEN;
    let mut variable = stream.get(end..var_end).ok_or(SsError::Truncated)?.to_vec();
    cipher.open(&mut variable)?;
    Ok((index, cipher, fixed, parse_request_header(&variable)?))
}

/// Build a response stream: salt, fixed header, first payload chunk.
pub fn build_response(
    psk: &[u8; KEY_LEN],
    salt: &[u8; SALT_LEN],
    request_salt: &[u8; SALT_LEN],
    timestamp: u64,
    data: &[u8],
) -> Vec<u8> {
    let mut cipher = SessionCipher::new(&session_key(psk, salt));
    let mut fixed = encode_fixed_response(timestamp, request_salt, data.len() as u16).to_vec();
    cipher.seal(&mut fixed);
    let mut payload = data.to_vec();
    cipher.seal(&mut payload);
    [&salt[..], &fixed, &payload].concat()
}

/// Read a response stream. Returns the fixed header and the first payload.
pub fn open_response(
    psk: &[u8; KEY_LEN],
    stream: &[u8],
    request_salt: &[u8; SALT_LEN],
) -> Result<(Fixed, Vec<u8>), SsError> {
    let salt = salt_of(stream);
    let mut cipher = SessionCipher::new(&session_key(psk, &salt));
    let end = SALT_LEN + SEALED_FIXED_RESPONSE;
    let mut fixed = stream
        .get(SALT_LEN..end)
        .ok_or(SsError::Truncated)?
        .to_vec();
    cipher.open(&mut fixed)?;
    let fixed = parse_fixed_response(&fixed, request_salt)?;
    let payload_end = end + fixed.length as usize + TAG_LEN;
    let mut payload = stream
        .get(end..payload_end)
        .ok_or(SsError::Truncated)?
        .to_vec();
    cipher.open(&mut payload)?;
    Ok((fixed, payload))
}

pub fn domain(name: &str) -> Target {
    Target::Domain(name.to_string())
}
