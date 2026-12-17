//! Session key derivation and the AEAD with a counting nonce.

use std::fmt;

use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_128_GCM};

use super::error::SsError;

/// Length of a pre-shared key and of a session key.
pub const KEY_LEN: usize = 16;
/// Length of a salt.
pub const SALT_LEN: usize = 16;
/// Length of the AEAD tag.
pub const TAG_LEN: usize = 16;

const KDF_CONTEXT: &str = "shadowsocks 2022 session subkey";

/// Derive the session key from the pre-shared key and the salt.
pub fn session_key(psk: &[u8; KEY_LEN], salt: &[u8; SALT_LEN]) -> [u8; KEY_LEN] {
    let mut hasher = blake3::Hasher::new_derive_key(KDF_CONTEXT);
    hasher.update(psk);
    hasher.update(salt);
    let mut key = [0u8; KEY_LEN];
    hasher.finalize_xof().fill(&mut key);
    key
}

/// AES-128-GCM with a 12-byte little-endian counter as nonce.
/// Each seal or open uses the counter, then adds one.
pub struct SessionCipher {
    key: LessSafeKey,
    counter: u64,
}

impl SessionCipher {
    pub fn new(key: &[u8; KEY_LEN]) -> SessionCipher {
        let unbound = UnboundKey::new(&AES_128_GCM, key).expect("AES-128 key has 16 bytes");
        SessionCipher {
            key: LessSafeKey::new(unbound),
            counter: 0,
        }
    }

    fn next_nonce(&mut self) -> Nonce {
        let mut bytes = [0u8; 12];
        bytes[..8].copy_from_slice(&self.counter.to_le_bytes());
        self.counter += 1;
        Nonce::assume_unique_for_key(bytes)
    }

    /// Encrypt `buf` in place and append the tag.
    pub fn seal(&mut self, buf: &mut Vec<u8>) {
        let nonce = self.next_nonce();
        self.key
            .seal_in_place_append_tag(nonce, Aad::empty(), buf)
            .expect("AES-GCM seal does not fail for small input");
    }

    /// Check the tag and decrypt `buf` in place. The tag is removed.
    pub fn open(&mut self, buf: &mut Vec<u8>) -> Result<(), SsError> {
        let nonce = self.next_nonce();
        let plain_len = self
            .key
            .open_in_place(nonce, Aad::empty(), buf)
            .map_err(|_| SsError::Decrypt)?
            .len();
        buf.truncate(plain_len);
        Ok(())
    }
}

impl fmt::Debug for SessionCipher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionCipher")
            .field("counter", &self.counter)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
#[path = "cipher_tests.rs"]
mod tests;
