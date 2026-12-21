//! Tray texts of the macOS "icon is hidden" dialog and of the notifications about important events.
//! A child module of `tray_texts`; the names are re-exported there.

use crate::node::output::APP_NAME;

// ---- macOS dialog "icon is hidden" ----

/// Dialog title: the icon is hidden in the menu bar.
#[cfg(target_os = "macos")]
pub fn hidden_icon_title_text() -> String {
    format!("The {APP_NAME} icon is hidden in the menu bar")
}
/// Dialog explanation: which switch to turn on in System Settings (section names vary with the system language, so none is quoted).
#[cfg(target_os = "macos")]
pub fn hidden_icon_hint_text() -> String {
    format!(
        "Open System Settings. In the list of apps allowed in the menu bar, turn on {APP_NAME}."
    )
}
/// First dialog button: open System Settings.
#[cfg(target_os = "macos")]
pub const HIDDEN_ICON_OPEN_SETTINGS_TEXT: &str = "Open System Settings";
/// Second dialog button: close without going there.
#[cfg(target_os = "macos")]
pub const HIDDEN_ICON_LATER_TEXT: &str = "Not now";

// ---- Notifications about important events ----

/// Title: a selected exit stopped answering.
pub(crate) const EXIT_LOST_TITLE: &str = "Exit offline";
/// Body: the named exits cannot be reached.
pub(crate) fn exit_lost_body(names: &str, strict: bool) -> String {
    let mut tail = super::sites_without_exit(strict).to_string();
    tail[..1].make_ascii_uppercase();
    format!("{names} can't be reached. {tail}.")
}
/// Title: the exit that was lost answers again.
pub(crate) const EXIT_BACK_TITLE: &str = "Exit is back";
/// Body: the named exits, which are online now, can be reached again.
pub(crate) fn exit_back_body(names: &str) -> String {
    format!("{names} can be reached again.")
}
/// Title: the node has been offline for a long time.
pub(crate) const OFFLINE_TITLE: &str = "No connection";
/// Body: how long the node has had no connection to other members.
pub(crate) fn offline_body(minutes: u64) -> String {
    format!("{APP_NAME} has had no connection to other members for {minutes} minutes.")
}
/// Title: a newer release is out.
pub(crate) const UPDATE_TITLE: &str = "Update available";
/// Body: the version that is available.
pub(crate) fn update_body(version: &str) -> String {
    format!("{APP_NAME} {version} is available.")
}
/// Title: a new member joined the main town.
pub(crate) const MEMBER_JOINED_TITLE: &str = "Member joined";
/// Body: who joined which town; `turn_off` adds that the admin may switch this computer off
/// (this run copied an invite).
pub(crate) fn member_joined_body(name: &str, town: Option<&str>, turn_off: bool) -> String {
    let place = town.map_or("your town".to_string(), |t| format!("\"{t}\""));
    let tail = if turn_off {
        " You can turn off this computer now."
    } else {
        ""
    };
    format!("{name} joined {place}.{tail}")
}
