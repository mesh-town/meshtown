//! The applications installed on this computer, for the page's app picker: macOS bundles and Linux `.desktop` files.

use std::path::{Path, PathBuf};

/// One application: the bundle's folder name (`Google Chrome.app`) or the list line of a Linux program, and where it is.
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
        .filter_map(|e| bundle(&e.path()).or_else(|| desktop_app(&e.path())))
        .collect()
}

fn bundle(path: &Path) -> Option<InstalledApp> {
    let name = path.file_name()?.to_str()?;
    (name.ends_with(".app") && path.is_dir()).then(|| InstalledApp {
        name: name.to_string(),
        path: path.to_path_buf(),
    })
}

/// The folders where applications are listed: bundles on macOS, `.desktop` files on Linux; none elsewhere.
pub(crate) fn default_roots() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        return mac_roots(home);
    }
    if cfg!(target_os = "linux") {
        return linux_roots(home);
    }
    Vec::new()
}

fn mac_roots(home: Option<PathBuf>) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = [
        "/Applications",
        "/Applications/Utilities",
        "/System/Applications",
        "/System/Applications/Utilities",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    roots.extend(home.map(|h| h.join("Applications")));
    roots
}

fn linux_roots(home: Option<PathBuf>) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = ["/usr/share/applications", "/usr/local/share/applications"]
        .iter()
        .map(PathBuf::from)
        .collect();
    roots.extend(home.map(|h| h.join(".local/share/applications")));
    roots
}

/// The program of a `.desktop` file on the disk, as one row of the list.
fn desktop_app(path: &Path) -> Option<InstalledApp> {
    if path.extension()? != "desktop" {
        return None;
    }
    let exec = desktop_exec(&std::fs::read_to_string(path).ok()?)?;
    let target = resolve_in(&exec, std::env::var_os("PATH").as_deref())?;
    Some(InstalledApp {
        name: list_line(&target)?,
        path: target,
    })
}

/// The `Exec=` command of the `[Desktop Entry]` group; nothing when the entry is hidden.
pub(crate) fn desktop_exec(text: &str) -> Option<String> {
    let mut in_entry = false;
    let mut exec = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
        } else if in_entry && matches!(line, "NoDisplay=true" | "Hidden=true") {
            return None;
        } else if let Some(value) = line.strip_prefix("Exec=").filter(|_| in_entry) {
            exec.get_or_insert(value);
        }
    }
    exec_program(exec?)
}

/// The first word of an `Exec=` value, after `env` and its `NAME=value` words. Field codes (`%U`) are never first.
pub(crate) fn exec_program(exec: &str) -> Option<String> {
    let mut words = exec.split_whitespace().map(|w| w.trim_matches('"'));
    let first = words.find(|w| *w != "env" && !w.contains('='))?;
    (!first.starts_with('%')).then(|| first.to_string())
}

/// The real file of `program`: a path as is, a bare name looked up in `path_var`. Nothing for `flatpak` and `snap`.
pub(crate) fn resolve_in(program: &str, path_var: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let found = if program.contains('/') {
        PathBuf::from(program)
    } else {
        std::env::split_paths(path_var?)
            .map(|dir| dir.join(program))
            .find(|p| p.is_file())?
    };
    let real = found.canonicalize().ok()?;
    let launcher = |p: &Path| {
        matches!(
            p.file_name().and_then(|n| n.to_str()),
            Some("flatpak" | "snap")
        )
    };
    (!launcher(&found) && !launcher(&real)).then_some(real)
}

/// The list line of a program: the file name in a system `bin` folder, else its folder with `/` on the end.
pub(crate) fn list_line(target: &Path) -> Option<String> {
    let dir = target.parent()?;
    let name = target.file_name()?.to_str()?;
    let system = [
        "/usr/bin",
        "/bin",
        "/usr/sbin",
        "/usr/local/bin",
        "/usr/games",
    ];
    if system.iter().any(|d| dir == Path::new(d)) {
        return Some(name.to_string());
    }
    Some(format!("{}/", dir.to_str()?.trim_end_matches('/')))
}
