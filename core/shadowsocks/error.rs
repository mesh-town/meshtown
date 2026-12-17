//! Errors of the Shadowsocks-2022 protocol layer.

use std::fmt;

/// Protocol error. The text never contains key material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SsError {
    /// The input is shorter than the format needs.
    Truncated,
    /// A chunk failed authentication.
    Decrypt,
    /// The header type byte is not the expected one.
    WrongType,
    /// The response header names another request salt.
    SaltMismatch,
    /// The address type is not known or the address is not valid.
    BadAddress,
    /// The padding is longer than 900 bytes.
    PaddingTooLong,
    /// The padding is longer than the rest of the header chunk.
    PaddingPastChunk,
    /// The header has no payload and no padding.
    EmptyHeader,
    /// The fixed header announces a wrong length.
    BadLength,
    /// The data is larger than one chunk can hold.
    TooLarge,
    /// The system random source failed.
    Random,
}

impl fmt::Display for SsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SsError::Truncated => "the data is too short",
            SsError::Decrypt => "a chunk failed authentication",
            SsError::WrongType => "the header has a wrong type",
            SsError::SaltMismatch => "the response names another request salt",
            SsError::BadAddress => "the target address is not valid",
            SsError::PaddingTooLong => "the padding is longer than 900 bytes",
            SsError::PaddingPastChunk => "the padding is longer than the header chunk",
            SsError::EmptyHeader => "the header has no payload and no padding",
            SsError::BadLength => "the header announces a wrong length",
            SsError::TooLarge => "the data is too large for one chunk",
            SsError::Random => "the random source failed",
        })
    }
}

impl std::error::Error for SsError {}
