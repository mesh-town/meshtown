//! The list of applications and the match of an executable's path against it. Pure functions.

/// The applications whose traffic goes into the mesh. An empty list means all of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AppList {
    entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    /// A bare file name (`app.exe`): the program in any folder.
    Name(String),
    /// A full path: that file only.
    Path(String),
    /// A bundle (`Some App.app`, or its full path): any program inside it, helpers included.
    Bundle(String),
    /// A folder (the line ends with `/`): any program below it.
    Folder(String),
}

/// The text of a path in one spelling: lower case, `\` for separators.
fn normal(text: &str) -> String {
    text.trim().replace('/', "\\").to_lowercase()
}

fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

/// Whether `image` lies inside the bundle: a bare bundle name is one folder of its path, a path of a bundle is
/// the start of it.
fn in_bundle(image: &str, bundle: &str) -> bool {
    if bundle.contains('\\') {
        return image
            .strip_prefix(bundle)
            .is_some_and(|rest| rest.starts_with('\\'));
    }
    image.split('\\').any(|part| part == bundle)
}

impl AppList {
    /// The list from its lines: blank lines and lines starting with `#` are skipped.
    pub(crate) fn parse(text: &str) -> Self {
        let entries = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(normal)
            .map(|l| {
                if l.ends_with('\\') {
                    Entry::Folder(l)
                } else if l.ends_with(".app") {
                    Entry::Bundle(l)
                } else if l.contains('\\') {
                    Entry::Path(l)
                } else {
                    Entry::Name(l)
                }
            })
            .collect();
        Self { entries }
    }

    /// The entries as lines, in the spelling `parse` reads back.
    pub(crate) fn lines(&self) -> Vec<String> {
        let text = |entry: &Entry| match entry {
            Entry::Name(text) | Entry::Path(text) | Entry::Bundle(text) | Entry::Folder(text) => {
                text.clone()
            }
        };
        self.entries.iter().map(text).collect()
    }

    /// No applications chosen: every one goes into the mesh.
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether the program at `image` (a full path) goes into the mesh.
    pub(crate) fn sends(&self, image: &str) -> bool {
        if self.entries.is_empty() {
            return true;
        }
        let image = normal(image);
        self.entries.iter().any(|entry| match entry {
            Entry::Name(name) => file_name(&image) == name,
            Entry::Path(path) => &image == path,
            Entry::Bundle(bundle) => in_bundle(&image, bundle),
            Entry::Folder(folder) => image.starts_with(folder.as_str()),
        })
    }
}
