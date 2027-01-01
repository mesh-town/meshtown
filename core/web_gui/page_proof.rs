//! The proof that the program on the page port knows the page token. Only this file computes and checks it.
//! A client sends a new nonce to `GET /api/auth/proof` and checks the reply before it sends the token.
//! The proof is `HMAC-SHA256(token, "meshtown page proof v1\n" + <address> + "\n" + <nonce>)`. The address is the
//! local address and port of the connection, so a reply from another address or port does not match.

use std::net::{Ipv4Addr, SocketAddr};

use data_encoding::HEXLOWER;
use ring::hmac;

use super::probe::{host_header, token_is_well_formed};
use crate::members::network_key::fill_random;

pub(crate) const PROOF_PATH: &str = "/api/auth/proof";
const CONTEXT: &str = "meshtown page proof v1\n";
const NONCE_BYTES: usize = 32;
/// The most bytes of a proof reply, head and body.
const REPLY_LIMIT: usize = 8 * 1024;

/// Whether the text is a nonce: 64 characters `0-9a-f`.
pub(crate) fn is_nonce(text: &str) -> bool {
    text.len() == 2 * NONCE_BYTES && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn key(token: &str) -> hmac::Key {
    hmac::Key::new(hmac::HMAC_SHA256, token.as_bytes())
}

fn message(address: SocketAddr, nonce: &str) -> String {
    format!("{CONTEXT}{address}\n{nonce}")
}

/// The proof that the node gives: 64 characters `0-9a-f`.
pub(crate) fn proof(token: &str, address: SocketAddr, nonce: &str) -> String {
    let tag = hmac::sign(&key(token), message(address, nonce).as_bytes());
    HEXLOWER.encode(tag.as_ref())
}

/// What the bytes of a proof reply say.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// The reply is not complete.
    More,
    Proven,
    NotProven,
    NotHttp,
}

/// One question to the program on `127.0.0.1:<port>`.
pub(crate) struct Challenge {
    address: SocketAddr,
    nonce: String,
}

impl Challenge {
    /// A challenge with a new nonce. `None` when the system gives no random bytes.
    pub(crate) fn new(port: u16) -> Option<Challenge> {
        let mut bytes = [0u8; NONCE_BYTES];
        fill_random(&mut bytes).ok()?;
        Some(Challenge {
            address: SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            nonce: HEXLOWER.encode(&bytes),
        })
    }

    /// The request bytes. It is HTTP/1.1, so the connection stays open for the request with the token.
    pub(crate) fn request(&self) -> String {
        let host = host_header(self.address.port());
        format!(
            "GET {PROOF_PATH}?nonce={} HTTP/1.1\r\nHost: {host}\r\n\r\n",
            self.nonce
        )
    }

    /// Whether the status and the body prove that the sender knows `token`. The comparison takes constant time.
    pub(crate) fn accepts(&self, token: &str, status: u16, body: &[u8]) -> bool {
        if status != 200 || !token_is_well_formed(token) {
            return false;
        }
        let json: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
        let Some(tag) = json["proof"]
            .as_str()
            .and_then(|p| HEXLOWER.decode(p.as_bytes()).ok())
        else {
            return false;
        };
        let message = message(self.address, &self.nonce);
        hmac::verify(&key(token), message.as_bytes(), &tag).is_ok()
    }

    /// Judges the bytes that have arrived. The reply needs a `Content-Length` and at most 8 KiB.
    pub(crate) fn verdict(&self, token: &str, reply: &[u8]) -> Verdict {
        if reply.len() > REPLY_LIMIT {
            return Verdict::NotProven;
        }
        let Some(at) = reply.windows(4).position(|w| w == b"\r\n\r\n") else {
            return Verdict::More;
        };
        let head = String::from_utf8_lossy(&reply[..at]);
        match (status_of(&head), length_of(&head)) {
            (None, _) => Verdict::NotHttp,
            (Some(200), Some(length)) => self.judge_body(token, &reply[at + 4..], length),
            _ => Verdict::NotProven,
        }
    }

    fn judge_body(&self, token: &str, body: &[u8], length: usize) -> Verdict {
        if length > REPLY_LIMIT {
            return Verdict::NotProven;
        }
        match body.get(..length) {
            None => Verdict::More,
            Some(body) if self.accepts(token, 200, body) => Verdict::Proven,
            Some(_) => Verdict::NotProven,
        }
    }
}

fn status_of(head: &str) -> Option<u16> {
    let line = head.lines().next()?;
    let rest = line.strip_prefix("HTTP/1.")?;
    rest.split_whitespace().nth(1)?.parse().ok()
}

fn length_of(head: &str) -> Option<usize> {
    head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        match name.eq_ignore_ascii_case("content-length") {
            true => value.trim().parse().ok(),
            false => None,
        }
    })
}

#[cfg(test)]
#[path = "page_proof_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "page_proof_tests_support.rs"]
pub(crate) mod test_support;

#[cfg(test)]
#[path = "stranger_tests_support.rs"]
pub(crate) mod stranger;
