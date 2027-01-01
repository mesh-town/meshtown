//! Node API paths: the main network lives under `/api/<tail>`, an added one under `/api/net/<slot>/<tail>`.

/// The summary of all networks (`GET /api/overview`).
pub(crate) const OVERVIEW_PATH: &str = "/api/overview";

/// How the page lets a person in (`GET /api/auth/status`). The path is open: it needs no token.
pub(crate) const AUTH_STATUS_PATH: &str = "/api/auth/status";

/// The latest GitHub release, as the node knows it (`GET /api/latest-release`).
pub(crate) const LATEST_RELEASE_PATH: &str = "/api/latest-release";

/// The path of `tail` for the network in `slot`; `None` is the main network.
pub(crate) fn api_path(slot: Option<&str>, tail: &str) -> String {
    match slot {
        None => format!("/api/{tail}"),
        Some(slot) => format!("/api/net/{slot}/{tail}"),
    }
}
