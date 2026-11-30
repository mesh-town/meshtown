//! The words appended to a tunnel status when it says why the VPN is down.

/// Appended to the reason of a strict tunnel that failed after the service took its start.
pub(super) const OFFLINE_NOTE: &str =
    " Apps in the virtual network stay offline until you turn the virtual network off.";

/// Appended to the reason of a start that found no default route: the node starts again by itself.
pub(super) const WAITING_NOTE: &str =
    " Mesh Town turns on the virtual network when the internet connection works again.";

/// Appended to the reason of a start that found another tunnel on the default route: the node starts again by
/// itself once that tunnel is gone.
pub(super) const OTHER_TUNNEL_NOTE: &str =
    " Mesh Town turns on the virtual network when that VPN turns off.";

/// `why` followed by `note` (which begins with a space), with a full stop between them when the reason has none.
pub(super) fn joined_note(why: &str, note: &str) -> String {
    match why.ends_with(['.', '!', '?']) {
        true => format!("{why}{note}"),
        false => format!("{why}.{note}"),
    }
}
