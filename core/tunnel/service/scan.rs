//! Which running programs the protection has not met yet. Pure: the list of running images comes from outside.

use crate::tunnel::apps::AppList;

/// The text of a path in one spelling: lower case, `\` for separators.
pub(crate) fn same_spelling(path: &str) -> String {
    path.trim().replace('/', "\\").to_lowercase()
}

/// The images of `images` that `list` picks, that are not the service's own `own_exe` and not in `known` yet,
/// each once. An empty list means all programs: they are fenced by one rule, there is nothing to find.
pub(crate) fn fresh(
    list: &AppList,
    own_exe: &str,
    images: &[String],
    known: &[String],
) -> Vec<String> {
    let mut seen: Vec<String> = known.iter().map(|p| same_spelling(p)).collect();
    seen.push(same_spelling(own_exe));
    let mut found = Vec::new();
    for image in images.iter().filter(|_| !list.is_empty()) {
        let spelled = same_spelling(image);
        if list.sends(image) && !seen.contains(&spelled) {
            seen.push(spelled);
            found.push(image.clone());
        }
    }
    found
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
