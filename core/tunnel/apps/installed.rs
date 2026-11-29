//! The applications installed on this computer, for the page's app picker.

use std::path::{Path, PathBuf};

/// One application bundle: the folder's name (`Google Chrome.app`) and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InstalledApp {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
}

/// The bundles that sit directly in each folder; the first folder wins on the same name; sorted by name, case aside.
pub(crate) fn installed_apps(roots: &[PathBuf]) -> Vec<InstalledApp> {
    let mut apps: Vec<InstalledApp> = Vec::new();
    for root in roots {
        for app in bundles_in(root) {
            if !apps.iter().any(|a| a.name == app.name) {
                apps.push(app);
            }
        }
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

fn bundles_in(root: &Path) -> Vec<InstalledApp> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| bundle(&e.path()))
        .collect()
}

fn bundle(path: &Path) -> Option<InstalledApp> {
    let name = path.file_name()?.to_str()?;
    (name.ends_with(".app") && path.is_dir()).then(|| InstalledApp {
        name: name.to_string(),
        path: path.to_path_buf(),
    })
}

/// The folders where macOS keeps applications; nothing on other systems.
pub(crate) fn default_roots() -> Vec<PathBuf> {
    if !cfg!(target_os = "macos") {
        return Vec::new();
    }
    let mut roots: Vec<PathBuf> = [
        "/Applications",
        "/Applications/Utilities",
        "/System/Applications",
        "/System/Applications/Utilities",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("Applications"));
    }
    roots
}
