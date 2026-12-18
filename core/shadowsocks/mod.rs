//! Shadowsocks support: the per-phone key store and the 2022 protocol (TCP, AES-128-GCM).
//!
//! Other modules:
//! - `chunk` — data chunks: `AEAD(length u16) || AEAD(data)`
//! - `cipher` — session key derivation and the AEAD with a counting nonce
//! - `error` — errors of the Shadowsocks-2022 protocol layer
//! - `handshake` — start of one connection: find the key, check time and salt, read the header
//! - `header` — request and response headers
//! - `hop` — SOCKS5 client side: reaches the target through the node's local proxy
//! - `keyring` — the server's key list, read again when its time or size changes
//! - `link` — the `ss://` link (SIP002) that a phone reads from a QR code
//! - `relay` — two copy loops between the phone and the SOCKS5 hop
//! - `replay` — replay protection: time window and salt memory
//! - `revoke` — closes open connections of a key that leaves the file
//! - `server` — the server: accepts phones on one TCP port, leads streams into the local SOCKS5 proxy
//! - `store` — the `shadowsocks.json` key file: one pre-shared key per phone
//! - `throttle` — server log lines, one per reason in 10 seconds
//! - `trial` — picks the key of a request by trial decryption of the fixed header

mod chunk;
mod cipher;
mod error;
mod handshake;
mod header;
mod hop;
mod keyring;
mod link;
mod relay;
mod replay;
mod revoke;
mod server;
mod store;
mod throttle;
mod trial;

#[cfg(test)]
mod server_test_util;
#[cfg(test)]
mod test_util;

pub use chunk::{open_length, open_payload, seal_chunk, MAX_CHUNK_DATA, SEALED_LEN_SIZE};
pub use cipher::{session_key, SessionCipher, KEY_LEN, SALT_LEN, TAG_LEN};
pub use error::SsError;
pub use header::{
    encode_fixed_request, encode_fixed_response, encode_request_header, parse_fixed_request,
    parse_fixed_response, parse_request_header, Fixed, Request, FIXED_REQUEST_LEN,
    FIXED_RESPONSE_LEN, MAX_PADDING, TYPE_REQUEST, TYPE_RESPONSE,
};
pub use link::phone_link;
pub use replay::{time_ok, SaltCache, MAX_TIME_DIFF, SALT_KEEP};
pub use server::spawn_server;
pub use store::{
    add_key, read_keys, remove_key, set_member, SsKey, KEYS_FILE_NAME, MAX_KEYS, PSK_LEN,
};
pub use trial::find_key;
