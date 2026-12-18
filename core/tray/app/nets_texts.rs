//! The words of the nested network menu. The flat menu keeps the texts of `tray_texts`.

/// The most member rows a network submenu lists before the "and N more" line.
pub(crate) const MAX_PEER_ROWS: usize = 8;

/// The inactive header of a network that is being joined.
pub(crate) const JOINING_TITLE: &str = "New town — joining…";
/// The "Invite a member" item of a network submenu.
pub(crate) const NET_INVITE_TEXT: &str = "Invite a member";

/// Who is in the town and who is online, counted without this computer: `only you`,
/// `you and 1 other, online`, `you and 5 others, 3 online`.
pub(crate) fn peers_who_text(online: u32, total: u32) -> String {
    if total == 0 {
        return "only you".to_string();
    }
    let noun = if total == 1 { "other" } else { "others" };
    let who = format!("you and {total} {noun}, ");
    match (online == total, total) {
        (false, _) => format!("{who}{online} online"),
        (true, 1) => format!("{who}online"),
        (true, 2) => format!("{who}both online"),
        (true, _) => format!("{who}all online"),
    }
}

/// The submenu header of an online network: `friends — you and 3 others, 2 online, 1 to accept`.
pub(crate) fn net_title_text(label: &str, online: u32, total: u32, admitting: u32) -> String {
    let base = format!("{label} — {}", peers_who_text(online, total));
    match admitting {
        0 => base,
        n => format!("{base}, {n} to accept"),
    }
}

/// The submenu header of a network where no other member is online; `others` is the number of other members.
pub(crate) fn net_offline_title_text(label: &str, others: u32) -> String {
    match others {
        0 => format!("{label} — only you"),
        _ => format!("{label} — other members are offline"),
    }
}

/// The tail of a header for an admin of the network: ` · you're an admin`; a member gets none.
pub(crate) fn admin_tail(admin: bool) -> &'static str {
    match admin {
        true => " · you're an admin",
        false => "",
    }
}

/// The grey invite row of a member who may not invite to an administered network.
pub(crate) fn net_invite_admins_only_text(label: &str) -> String {
    format!("Only admins can invite to \"{label}\"")
}

pub(crate) fn invite_copied_text(label: &str) -> String {
    format!("Invite to \"{label}\" copied ✓")
}

pub(crate) fn invite_copied_line(label: &str) -> String {
    format!("Invite to \"{label}\" copied. It works once, for 24 hours. Send it privately.")
}

pub(crate) fn serve_text(label: &str) -> String {
    format!("Let members of \"{label}\" open sites through this computer")
}

pub(crate) fn peer_online_text(name: &str, country: Option<&str>) -> String {
    format!("{} — online", peer_name(name, country))
}

pub(crate) fn peer_offline_row_text(name: &str, country: Option<&str>) -> String {
    format!("{} — offline", peer_name(name, country))
}

fn peer_name(name: &str, country: Option<&str>) -> String {
    match country {
        Some(c) => format!("{name} · {c}"),
        None => name.to_string(),
    }
}

pub(crate) fn more_peers_text(rest: usize) -> String {
    format!("and {rest} more. Open Members…")
}

pub(crate) fn open_members_text(label: &str) -> String {
    format!("Open Members of \"{label}\"…")
}

/// The note about a town an admin deleted; a note without a name says "one of your towns".
pub(crate) fn net_deleted_text(label: &str) -> String {
    match label.trim() {
        "" => "An admin deleted one of your towns. Open Members…".to_string(),
        name => format!("An admin deleted \"{name}\". Open Members…"),
    }
}

pub(crate) fn admit_text(label: &str) -> String {
    format!("A computer is waiting to join \"{label}\". Open Members…")
}

/// The icon hint tail for a network where no other member is online.
pub(crate) fn no_connection_tail(label: &str, others: u32) -> String {
    match others {
        0 => format!(" · {label}: only you"),
        _ => format!(" · {label}: other members are offline"),
    }
}

#[cfg(test)]
#[path = "nets_texts_tests.rs"]
mod tests;
