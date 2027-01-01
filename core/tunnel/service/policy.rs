//! What the service lets in: who may use the pipe, which program may be installed as the service.

/// The access of a user on the pipe: read and write, without the right to create an instance of it
/// (`FILE_CREATE_PIPE_INSTANCE` is `FILE_APPEND_DATA`, `0x4`, which `FILE_GENERIC_WRITE` includes). The security
/// descriptor grants exactly this, and the node opens the pipe with exactly this, not with `GENERIC_WRITE`.
pub(crate) const USER_PIPE_ACCESS: u32 = 0x0012_019b;

/// Whether `text` is a SID in its string form, `S-1-<authority>-<sub>…`, and nothing else (it goes into a
/// security descriptor string, where any other character would add a rule).
pub(crate) fn is_sid(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let numbers = parts.iter().skip(2).all(|p| is_number(p));
    text.len() <= 184 && parts.len() >= 4 && parts[0] == "S" && parts[1] == "1" && numbers
}

/// Whether `text` is the SID of a user account, not of a group or a built-in identity: `S-1-5-21-a-b-c-RID`
/// (local or domain) or `S-1-12-1-a-b-c-d` (Entra ID), eight parts.
pub(crate) fn is_account_sid(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let form = matches!(parts.get(2..4), Some(["5", "21"] | ["12", "1"]));
    is_sid(text) && parts.len() == 8 && form
}

fn is_number(part: &str) -> bool {
    !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())
}

/// The security descriptor of the pipe: full access for SYSTEM, read and write for each of `users`. No users, or
/// a text that is not a SID among them — none.
pub(crate) fn pipe_sddl(users: &[String]) -> Option<String> {
    if users.is_empty() || !users.iter().all(|u| is_sid(u)) {
        return None;
    }
    let rules: String = users
        .iter()
        .map(|sid| format!("(A;;{USER_PIPE_ACCESS:#x};;;{sid})"))
        .collect();
    Some(format!("D:P(A;;GA;;;SY){rules}"))
}

/// The folders of a Windows path in one spelling (lower case, `\`), or none if the path is not a plain one: a
/// network or device path, `.` or `..`, a name Windows would trim, a stream.
fn parts(path: &str) -> Option<Vec<String>> {
    let path = path.replace('/', "\\").to_lowercase();
    let plain = |p: &&str| *p != "." && *p != ".." && !p.ends_with(['.', ' ']);
    let list: Vec<&str> = path.split('\\').collect();
    let drive = list
        .first()
        .is_some_and(|d| matches!(d.as_bytes(), [letter, b':'] if letter.is_ascii_alphabetic()));
    let rest = list.get(1..).unwrap_or_default();
    let ok = drive
        && rest
            .iter()
            .all(|p| !p.is_empty() && plain(p) && !p.contains(':'));
    ok.then(|| list.iter().map(|p| p.to_string()).collect())
}

/// Whether `path` names a file on a drive of this computer. To open any other path can send the service to
/// another computer or to a device.
pub(crate) fn is_local_file(path: &str) -> bool {
    parts(path).is_some_and(|list| list.len() > 1)
}

/// Whether the file `exe` lies inside the folder `dir`; both are plain Windows paths.
pub(crate) fn under(exe: &str, dir: &str) -> bool {
    match (parts(exe), parts(dir)) {
        (Some(exe), Some(dir)) => exe.len() > dir.len() && exe.starts_with(&dir),
        _ => false,
    }
}

/// The users of the service after `sid` is added: the valid ones among `current`, without repeats, then `sid`
/// if it is valid and not there yet.
pub(crate) fn merge_users(current: &[String], sid: &str) -> Vec<String> {
    let mut users: Vec<String> = Vec::new();
    for one in current.iter().map(String::as_str).chain([sid]) {
        let new = is_sid(one) && !users.iter().any(|u| u.eq_ignore_ascii_case(one));
        if new {
            users.push(one.to_string());
        }
    }
    users
}

#[cfg(test)]
#[path = "policy_tests.rs"]
mod tests;
