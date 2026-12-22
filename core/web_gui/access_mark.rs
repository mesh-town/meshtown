//! The mark of the owner's page-access choice: an empty file next to `web-token`.

use std::path::Path;

/// The mark file name. The file is empty; its presence is the whole fact.
pub(crate) const ACCESS_CHOSEN_FILE_NAME: &str = "web-access-chosen";

/// True when the owner has chosen `web.access`. No directory means no mark.
pub(crate) fn is_access_chosen(dir: Option<&Path>) -> bool {
    dir.is_some_and(|d| d.join(ACCESS_CHOSEN_FILE_NAME).exists())
}

/// Writes the mark. An existing mark stays as it is.
pub(crate) fn mark_access_chosen(dir: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(ACCESS_CHOSEN_FILE_NAME))
        .map(|_| ())
}

#[cfg(test)]
#[path = "access_mark_tests.rs"]
mod tests;
