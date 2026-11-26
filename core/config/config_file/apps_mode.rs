//! `AppsMode`: which applications the VPN mode carries (`tunnel.apps_mode`).

/// Whether the VPN carries every application or only the listed ones. The list is kept in both modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppsMode {
    /// Every application goes through the VPN; the stored list is not used.
    #[default]
    All,
    /// Only the applications in `tunnel.apps` go through the VPN.
    Selected,
}

impl AppsMode {
    /// Returns the value in the file: `all` | `selected`.
    pub fn as_str(self) -> &'static str {
        match self {
            AppsMode::All => "all",
            AppsMode::Selected => "selected",
        }
    }

    /// The inverse of `as_str`; an unknown string gives `None`.
    pub fn parse(s: &str) -> Option<AppsMode> {
        match s {
            "all" => Some(AppsMode::All),
            "selected" => Some(AppsMode::Selected),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "apps_mode_tests.rs"]
mod tests;
