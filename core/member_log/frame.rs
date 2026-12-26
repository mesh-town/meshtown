//! The bytes of `meshtown/log/1`.
//!
//! The request is one byte, the version. The reply is the version and a code; after code 0 comes the text of the
//! report. The last line of a whole report is `END_LINE`: text without it was cut.

pub(crate) const VERSION: u8 = 1;

pub(crate) const CODE_OK: u8 = 0;
/// The log is not open for this member. One code for all reasons: a member does not learn the list.
pub(crate) const CODE_REFUSED: u8 = 1;
pub(crate) const CODE_NO_LOG: u8 = 3;
pub(crate) const CODE_BAD_REQUEST: u8 = 6;
pub(crate) const CODE_BUSY: u8 = 7;

pub(crate) const END_LINE: &str = "== End of report ==";

pub(crate) fn encode_reply(code: u8) -> [u8; 2] {
    [VERSION, code]
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;
