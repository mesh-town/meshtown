//! Data chunks: `AEAD(length u16) || AEAD(data)`.

use super::cipher::{SessionCipher, TAG_LEN};
use super::error::SsError;

/// Size of a sealed length chunk. A stream reads this many bytes first.
pub const SEALED_LEN_SIZE: usize = 2 + TAG_LEN;
/// The most data one chunk holds.
pub const MAX_CHUNK_DATA: usize = 0xFFFF;

/// Seal `data` as one length chunk followed by one payload chunk.
pub fn seal_chunk(cipher: &mut SessionCipher, data: &[u8]) -> Result<Vec<u8>, SsError> {
    if data.len() > MAX_CHUNK_DATA {
        return Err(SsError::TooLarge);
    }
    let mut out = (data.len() as u16).to_be_bytes().to_vec();
    cipher.seal(&mut out);
    let mut payload = data.to_vec();
    cipher.seal(&mut payload);
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Open a sealed length chunk. Returns the data length of the next chunk.
/// The caller reads `length + 16` bytes next.
pub fn open_length(cipher: &mut SessionCipher, sealed: &[u8]) -> Result<usize, SsError> {
    if sealed.len() != SEALED_LEN_SIZE {
        return Err(SsError::Truncated);
    }
    let mut buf = sealed.to_vec();
    cipher.open(&mut buf)?;
    Ok(u16::from_be_bytes([buf[0], buf[1]]) as usize)
}

/// Open a sealed payload chunk.
pub fn open_payload(cipher: &mut SessionCipher, sealed: &[u8]) -> Result<Vec<u8>, SsError> {
    if sealed.len() < TAG_LEN {
        return Err(SsError::Truncated);
    }
    let mut buf = sealed.to_vec();
    cipher.open(&mut buf)?;
    Ok(buf)
}

#[cfg(test)]
#[path = "chunk_tests.rs"]
mod tests;
