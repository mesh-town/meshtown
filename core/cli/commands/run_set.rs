//! `run --set <path>=<value>`: every assignment is checked before anything starts; a refusal is a usage error.

use super::config::assign::parse_assignment;
use crate::cli::exit::UsageError;
use crate::cli::program_name::program_name;
use crate::config::config_file::{FieldSet, SetRefusal};

/// Checks the `--set` values in the order typed.
pub(super) fn set_fields(texts: &[String]) -> anyhow::Result<Vec<FieldSet>> {
    texts.iter().map(|t| one(t)).collect()
}

fn one(text: &str) -> anyhow::Result<FieldSet> {
    parse_assignment(text).map_err(|refusal| {
        anyhow::Error::new(UsageError(format!(
            "--set {text}: {}. For help, run: {} run --help",
            reason(&refusal, text),
            program_name()
        )))
    })
}

fn reason(refusal: &SetRefusal, text: &str) -> String {
    match refusal {
        SetRefusal::Unknown(_) if !text.contains('=') => {
            "write the setting as PATH=VALUE".to_string()
        }
        SetRefusal::Unknown(path) => format!("there is no setting `{path}`"),
        SetRefusal::NetworkKey => format!(
            "this option cannot set the town key. Use --key, or `{} join`",
            program_name()
        ),
        SetRefusal::ReadOnly("web.port") => "set the page port with --web-port".to_string(),
        SetRefusal::ReadOnly(path) => format!("this option cannot change `{path}`"),
        SetRefusal::BadValue { path, expected } => format!("`{path}` expects {expected}"),
    }
}

#[cfg(test)]
#[path = "run_set_tests.rs"]
mod tests;
