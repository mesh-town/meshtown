//! Which running programs the protection has not met yet. Pure: the list of running images comes from outside.

use crate::tunnel::apps::AppList;
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::policy::is_local_file;

/// The text of a path in one spelling: lower case, `\` for separators.
pub(crate) fn same_spelling(path: &str) -> String {
    path.trim().replace('/', "\\").to_lowercase()
}

/// The images of `images` that `list` picks, that are not the service's own `own_exe` and not in `known` yet,
/// each once. An image that is not on a drive of this computer is not taken: it gets no filter. An empty list
/// means all programs: they are fenced by one rule, there is nothing to find.
pub(crate) fn fresh(
    list: &AppList,
    own_exe: &str,
    images: &[String],
    known: &[String],
) -> Vec<String> {
    let mut seen: Vec<String> = known.iter().map(|p| same_spelling(p)).collect();
    seen.push(same_spelling(own_exe));
    let mut found = Vec::new();
    let local = |image: &&String| !list.is_empty() && is_local_file(image);
    for image in images.iter().filter(local) {
        let spelled = same_spelling(image);
        if list.sends(image) && !seen.contains(&spelled) {
            seen.push(spelled);
            found.push(image.clone());
        }
    }
    found
}

/// The images of `images` that the programs of `hold` pick and its filters do not cover yet.
pub(crate) fn for_hold(hold: &Hold, own_exe: &str, images: &[String]) -> Vec<String> {
    if hold.apps.is_empty() {
        return Vec::new();
    }
    let list = AppList::parse(&hold.apps.join("\n"));
    let known: Vec<String> = hold.apps.iter().chain(&hold.paths).cloned().collect();
    fresh(&list, own_exe, images, &known)
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
