//! Text table for the tray's user-facing screen: menu labels, status lines, hints and the texts of the
//! macOS dialog. Only human-readable text lives here — log and error lines stay next to the code.
//! A fixed string is a constant (`*_TEXT`; some constants keep older names such as `REASON_*`, `*_LINE`, `EMPTY_HINT`,
//! `SUBMENU_TITLE`, `DISABLED_HINT`, and the function `quit_text()`), a
//! string with substitutions is a function `*_text(..)` with the same `format!`. There is no logic here:
//! only the wording of this table changes when the text is edited.

use crate::node::output::{APP_NAME, NET_NAME};

// ---- Node and invite items ----

/// Text of the "Start Mesh Town" menu item.
pub(crate) const START_TEXT: &str = "Start Mesh Town";
/// Text of the "Stop Mesh Town" menu item.
pub(crate) const STOP_TEXT: &str = "Stop Mesh Town";
/// Text of the node item while the node is stopping.
pub(crate) const NODE_ITEM_STOPPING_TEXT: &str = "Stopping…";
/// Label of the invite item at rest.
pub(crate) const INVITE_TEXT: &str = "Invite a member";
/// Label of the invite item after the invite was copied to the clipboard (shown for ten seconds).
pub(crate) const INVITE_COPIED_TEXT: &str = "Invite copied ✓";
/// Label of the checkbox that lets members open sites through this computer.
pub(crate) const SERVE_TEXT: &str = "Let members open sites through this computer";
/// Text of the quit menu item: an action, not the app name.
pub(crate) fn quit_text() -> String {
    "Quit Mesh Town".to_string()
}
/// Text of the about menu item for a version.
pub(crate) fn about_text(version: &str) -> String {
    format!("About Mesh Town {version}…")
}
/// Text of the about menu item of this build.
pub(crate) fn about_item_text() -> String {
    about_text(env!("CARGO_PKG_VERSION"))
}

// ---- Reasons for an invite or checkbox failure ----

/// The node answered 409 `not_admin`: only admins of the town issue invites.
pub(crate) const REASON_NOT_ADMIN: &str = "only admins can invite to this town";
/// Other node answers and network failures.
pub(crate) const REASON_NO_ANSWER: &str = "Mesh Town didn't create an invite";
/// No clipboard program in the system.
pub(crate) const REASON_NO_TOOL: &str = "install wl-copy, xclip or xsel";
/// A clipboard program exists but did not accept the string.
pub(crate) const REASON_CLIP_FAILED: &str = "the clipboard didn't accept the text";
/// The node did not accept the `exit.enabled` change after two rounds.
pub(crate) const REASON_SERVE_REFUSED: &str = "Mesh Town didn't accept the change";

// ---- First menu line: invite and checkbox notes ----

/// First menu line after a successful copy: the invite is single-use, it must not go to a group chat.
pub(crate) const INVITE_COPIED_LINE: &str =
    "Invite copied. It works once, for 24 hours. Send it privately.";
/// First menu line when only the issuing computer can let the invite in.
pub(crate) const INVITE_COPIED_ISSUER_ONLY_LINE: &str =
    "Invite copied. Keep this computer on. Only it can accept them.";
/// First menu line when the invite can be accepted by the issuer and one more node.
pub(crate) const INVITE_COPIED_ISSUER_AND_ONE_LINE: &str =
    "Invite copied. Keep this computer on until they join.";

/// System notification title after copying an invite that depends on this computer; the product is named
/// because some systems label the notification with another sender.
pub(crate) const INVITE_NOTICE_TITLE: &str = "Mesh Town — keep this computer on";
/// Notification body when only the issuing computer can let the invite in.
pub(crate) const INVITE_NOTICE_ISSUER_ONLY_BODY: &str =
    "Keep this computer on until they join. Only this computer can accept them.";
/// Notification body when the issuer and one more member can let the invite in.
pub(crate) const INVITE_NOTICE_ISSUER_AND_ONE_BODY: &str =
    "Keep this computer on until they join. Only this computer and one member can accept them.";
/// Label of the item and first menu line when the invite could not be copied.
pub(crate) fn invite_copy_failed_text(reason: &str) -> String {
    format!("Couldn't copy the invite: {reason}")
}
/// First menu line when the "Allow sites to open" checkbox could not be turned on.
pub(crate) fn serve_enable_failed_text(reason: &str) -> String {
    format!("Couldn't turn on the exit on this computer: {reason}")
}
/// First menu line when the "Allow sites to open" checkbox could not be turned off.
pub(crate) fn serve_disable_failed_text(reason: &str) -> String {
    format!("Couldn't turn off the exit on this computer: {reason}")
}

// ---- Menu status line (the item is inactive) ----

/// There is no node. Sites open directly; with the strict choice they do not open.
pub(crate) fn status_absent_text(strict: bool) -> String {
    match strict {
        true => format!("{NET_NAME} is stopped — sites in the browser don't open"),
        false => {
            format!("{NET_NAME} is stopped — sites in the browser open directly, without an exit")
        }
    }
}
/// What happens to sites while no chosen exit is online.
fn sites_without_exit(strict: bool) -> &'static str {
    match strict {
        true => "sites don't open",
        false => "sites open directly and see where you really are",
    }
}
/// Our own node was removed from the town: nothing opens through it.
pub(crate) fn status_excluded_text() -> String {
    format!("This computer is no longer in your town — sites won't open through {NET_NAME}")
}
/// The menu item shown while a node waits to join; a click opens the members section.
pub(crate) const ADMIT_ITEM_TEXT: &str = "A computer is waiting to join. Open Members…";
/// The tail of the icon hint while a node waits to join.
pub(crate) const ADMIT_TOOLTIP_TAIL: &str = " · a computer is waiting to join";
/// The tail of the icon hint while this computer waits for members to confirm it.
pub(crate) const PENDING_TOOLTIP_TAIL: &str = " · waiting for members to accept this computer";
/// The inactive menu line shown while this node relays between other members.
pub(crate) const RELAYING_ITEM_TEXT: &str = "Passing traffic for other members";
/// The text of the relaying line; `None` — the line is absent.
pub(crate) fn relaying_item_text(relaying: bool) -> Option<&'static str> {
    relaying.then_some(RELAYING_ITEM_TEXT)
}
/// The node is starting.
pub(crate) fn status_starting_text() -> String {
    format!("{NET_NAME} is starting…")
}
/// The node is stopping.
pub(crate) const STATUS_STOPPING_TEXT: &str = "Mesh Town is stopping…";
/// The node is not responding (the page is unavailable, or the node is unknown without another reason).
pub(crate) fn status_unresponsive_text() -> String {
    format!("{NET_NAME} is not responding")
}
/// The node page port is in use by another program.
pub(crate) fn status_page_port_busy_text(port: u16) -> String {
    format!("{NET_NAME} isn't running: another program uses page port {port}")
}
/// The node page is turned off in the settings file, so the icon cannot see the node.
pub(crate) const STATUS_PAGE_DISABLED_TEXT: &str =
    "The icon can't reach Mesh Town: the page is off";
/// The "as usual" exit is selected.
pub(crate) fn route_direct_text() -> String {
    "In the browser, sites open directly".to_owned()
}
/// One exit is selected and it is online.
/// `relayed`: our path to the exit goes through another member.
pub(crate) fn route_via_text(name: &str, relayed: bool) -> String {
    if relayed {
        return format!(
            "In the browser, sites open through {name} (reached through another member)"
        );
    }
    format!("In the browser, sites open through {name}")
}
/// The selected exit is offline; `mark` is the sign before the name.
pub(crate) fn route_exit_offline_text(mark: &str, name: &str, strict: bool) -> String {
    let tail = match strict {
        true => "sites don't open until it's back",
        false => sites_without_exit(false),
    };
    format!("{mark} {name} is offline — {tail}")
}
/// The selected exit is overloaded (we may reach it through another member too).
pub(crate) fn route_exit_busy_text(mark: &str, name: &str) -> String {
    format!("{mark} {name} is overloaded — some sites may not open")
}
/// The sign before an overloaded exit in the status line and the "Exit via…" list.
pub(crate) const BUSY_EXIT_MARK: &str = "🟠";
/// The tail of a member row or an unselected exit item while that member's exit is overloaded.
pub(crate) const OVERLOADED_TAIL: &str = " · overloaded";
/// The menu item shown while this computer's own exit turns members away; a click opens the members section.
/// The warning sign in front makes the item stand out among plain lines, like the coloured marks of exits.
pub(crate) const OWN_OVERLOAD_ITEM_TEXT: &str =
    "⚠️ This computer refuses connections from members. Open Members…";
/// The tail of the icon hint while this computer's own exit turns members away.
pub(crate) const OWN_OVERLOAD_TOOLTIP_TAIL: &str = " · refusing connections from members";
/// Several exits are selected and none is online.
pub(crate) fn route_all_offline_text(strict: bool) -> String {
    format!(
        "Chosen members are offline — {}",
        sites_without_exit(strict)
    )
}
/// Grey icon: not joined to a town yet.
pub(crate) fn net_none_status_text() -> String {
    "You haven't joined a town yet".to_string()
}
/// Grey icon: connecting to your town.
pub(crate) fn net_connecting_status_text() -> String {
    "Connecting to your town…".to_string()
}
/// Grey icon: no other member is on the line. `others` is the number of other members of the town.
pub(crate) fn net_lost_status_text(others: u32) -> String {
    match others {
        0 => "Only you in your town for now",
        1 => "The other member is offline",
        _ => "All other members are offline",
    }
    .to_string()
}

// ---- The "Open" item and its hints ----

/// The "Open" item when the node page is ready.
pub(crate) fn page_open_text() -> String {
    format!("Open {APP_NAME}…")
}
/// The item that opens the form for adding one more town.
pub(crate) const ADD_NET_TEXT: &str = "Add a town…";
/// The flat-menu invite item for a member who may not invite.
pub(crate) const INVITE_ADMINS_ONLY_TEXT: &str = "Only admins can invite";
/// The "Open" item while not yet joined to a town.
pub(crate) fn page_join_text() -> String {
    "Join or create a town…".to_string()
}
/// The "Open" item while the node page is starting.
pub(crate) const PAGE_STARTING_TEXT: &str = "Mesh Town page is starting…";
/// The "Open" item when the node page is unavailable.
pub(crate) const PAGE_UNAVAILABLE_TEXT: &str = "Mesh Town page is unavailable";
/// Second (grey) menu item when the node page is turned off.
pub(crate) const DISABLED_HINT: &str =
    "Turn on web.enabled in the settings file. Then restart Mesh Town.";
/// Second (grey) menu item when the page port is in use.
pub(crate) fn port_busy_hint_text() -> String {
    format!("Close that program. Then \"{START_TEXT}\" will be available.")
}

// ---- Why the node did not start ----

/// The proxy port is in use by another program right now.
pub(crate) fn start_proxy_busy_text(port: u16) -> String {
    format!("{NET_NAME} isn't running: another program uses proxy port {port}")
}
/// According to the node log, the proxy port was in use at start.
pub(crate) fn start_proxy_was_busy_text(port: u16) -> String {
    format!("{NET_NAME} isn't running: proxy port {port} was in use")
}
/// The node stopped with a known exit code.
pub(crate) fn start_failed_code_text(code: i32) -> String {
    format!("{NET_NAME} stopped with an error (code {code})")
}
/// The node stopped with an error and there is no code.
pub(crate) fn start_failed_text() -> String {
    format!("{NET_NAME} stopped with an error")
}
/// The node stopped; the reason is a line from the node log.
pub(crate) fn start_failed_with_text(reason: &str) -> String {
    format!("{NET_NAME} stopped: {reason}")
}
/// Hint for a proxy port that is in use right now.
pub(crate) fn start_proxy_busy_hint_text() -> String {
    format!("Close that program. Then click \"{START_TEXT}\".")
}
/// Hint for a proxy port that was in use at start.
pub(crate) fn start_proxy_was_busy_hint_text() -> String {
    format!("Click \"{START_TEXT}\" again")
}
/// Hint: details are in the node log next to the settings file.
pub(crate) fn node_log_hint_text(log_name: &str) -> String {
    format!("Details: {log_name}, next to the settings file")
}

// ---- "Exit via…" submenu ----

/// Title of the tray submenu.
pub(crate) const SUBMENU_TITLE: &str = "Choose an exit";
/// Hint of the empty submenu: no member offers itself as an exit.
pub(crate) const EMPTY_HINT: &str = "No member lets sites open through their computer yet";
/// Text of the first submenu item — sites open as usual.
pub(crate) fn direct_text() -> String {
    "Directly, without an exit".to_owned()
}
/// Label of a member without a name: "member <short id>".
pub(crate) fn peer_unnamed_text(id: &str) -> String {
    format!("Member {id}")
}
/// Label of a member that is offline.
pub(crate) fn peer_offline_text(base: &str) -> String {
    format!("{base} (offline)")
}

// ---- Proxy item ----

/// The proxy is turned off in the settings file.
pub(crate) const PROXY_OFF_SETTINGS_TEXT: &str = "Proxy is off in the settings file";
/// The proxy is turned off by a flag for this run.
pub(crate) const PROXY_OFF_FLAG_TEXT: &str = "Proxy is off until Mesh Town restarts";
/// The proxy is on and the address did not split into host and port.
pub(crate) fn proxy_on_addr_text(addr: &str) -> String {
    format!("Browser proxy: {addr} (SOCKS5 or HTTP)")
}
/// The proxy is on and the host and port are known.
pub(crate) fn proxy_on_host_port_text(host: &str, port: &str) -> String {
    format!("Browser proxy: {host}, port {port} (SOCKS5 or HTTP, no password)")
}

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
    let mut tail = sites_without_exit(strict).to_string();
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
