//! `Reply` and `ApiError`: the outcome of an exchange with the node page, before and after classification (`docs/WEB-API.md`).
//! Classification `(status, body) → Reply` is in `classify.rs`; parsing of raw bytes is in `response.rs`.

use serde_json::Value;

/// The page's reply, classified per the contract (`docs/WEB-API.md`).
#[derive(Debug)]
pub(crate) enum Reply {
    Ok(Value),
    Accepted,
    Unauthorized,
    Stopping,
    /// 409 `not_admin`: the network lets only its admins do this.
    NotAdmin,
    /// 409 `busy`: the node refuses for now and says why in `message`.
    Busy(String),
    OtherStatus(u16),
}

/// A failure before classification: network, timeout or non-HTTP.
#[derive(Debug)]
pub(crate) enum ApiError {
    Refused,
    Timeout,
    NotHttp(String),
    /// The reply did not prove that the program knows the token. The token was not sent.
    NotProven,
    /// The same, but the program is a node: an older version, or a node with other settings.
    OtherNode,
}
