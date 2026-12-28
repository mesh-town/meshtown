//! The texts of the country submenus of "Exit via…". A part of `tray_texts`.

/// The first item of a country submenu: any exit of this country.
pub(crate) const ANY_EXIT_TEXT: &str = "Any";
/// The title of a country submenu when the country or one of its members is chosen.
pub(crate) fn chosen_country_text(code: &str) -> String {
    format!("✓ {code}")
}
/// The title of the chosen country when none of its exits is online; `mark` is the sign before the code.
pub(crate) fn offline_country_text(mark: &str, code: &str) -> String {
    format!("{mark} {code}")
}
