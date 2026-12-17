//! The `ss://` link (SIP002) that a phone program reads from a QR code.

use super::store::SsKey;

const METHOD: &str = "2022-blake3-aes-128-gcm";

/// Percent-encode every byte that is not an unreserved character.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(char::from(byte))
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Split `host:port`. The port is read as a number, so `0080` gives 80. An IPv6 host keeps its brackets.
fn split_endpoint(endpoint: &str) -> Option<(&str, u16)> {
    let (host, port) = endpoint.trim().rsplit_once(':')?;
    let port: u16 = port.parse().ok()?;
    (!host.is_empty() && port != 0).then_some((host, port))
}

/// The link of a phone key, or `None` when the endpoint is empty or not `host:port`.
pub fn phone_link(key: &SsKey, endpoint: &str) -> Option<String> {
    let (host, port) = split_endpoint(endpoint)?;
    let psk = encode(&data_encoding::BASE64.encode(&key.psk));
    let name = encode(&key.name);
    Some(format!("ss://{METHOD}:{psk}@{host}:{port}#{name}"))
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
