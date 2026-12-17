//! Pick the key of a request by trial decryption of the fixed header.

use super::cipher::{session_key, SessionCipher, KEY_LEN, SALT_LEN};
use super::header::{parse_fixed_request, Fixed, FIXED_REQUEST_LEN};

use super::cipher::TAG_LEN;

/// Try each key on the sealed fixed header. Returns the index of the key that
/// opens it, the cipher (nonce already advanced) and the parsed header.
pub fn find_key(
    keys: &[[u8; KEY_LEN]],
    salt: &[u8; SALT_LEN],
    sealed_fixed: &[u8],
) -> Option<(usize, SessionCipher, Fixed)> {
    if sealed_fixed.len() != FIXED_REQUEST_LEN + TAG_LEN {
        return None;
    }
    keys.iter().enumerate().find_map(|(index, psk)| {
        let mut cipher = SessionCipher::new(&session_key(psk, salt));
        let mut buf = sealed_fixed.to_vec();
        cipher.open(&mut buf).ok()?;
        let fixed = parse_fixed_request(&buf).ok()?;
        Some((index, cipher, fixed))
    })
}

#[cfg(test)]
#[path = "trial_tests.rs"]
mod tests;
