//! The protection of the chosen programs as the service keeps it: what is recorded (the list the tunnel was
//! started with and the paths of the programs found running) and its one-line spelling in the registry.

use serde::{Deserialize, Serialize};

use crate::tunnel::apps::AppList;

/// The record: an empty `apps` means all applications.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hold {
    #[serde(default)]
    pub(crate) apps: Vec<String>,
    #[serde(default)]
    pub(crate) paths: Vec<String>,
}

impl Hold {
    /// The record for a start with `list`: the paths of `saved` that the list picks stay, the others go.
    pub(crate) fn for_start(list: &AppList, saved: Option<Hold>) -> Self {
        let kept = |path: &String| list.sends(path);
        let paths = saved.map(|s| s.paths).unwrap_or_default();
        Self {
            apps: list.lines(),
            paths: paths.into_iter().filter(kept).collect(),
        }
    }

    pub(crate) fn encode(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The record in `text`; none for anything that is not one.
    pub(crate) fn decode(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }
}

#[cfg(test)]
#[path = "hold_tests.rs"]
mod tests;
