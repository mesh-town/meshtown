//! `run --set <path>=<value>`: every assignment is checked before anything starts; a refusal is a usage error.

use crate::cli::commands::config::assign::parse_assignment;
use crate::cli::exit::UsageError;
use crate::cli::program_name::program_name;
use crate::config::config_file::{
    load_config_file, CliOverrides, ConfigSource, FieldSet, LoadedConfigFile, SetRefusal, Settings,
};

/// Checks the `--set` values in the order typed.
pub(super) fn set_fields(texts: &[String]) -> anyhow::Result<Vec<FieldSet>> {
    texts.iter().map(|t| one(t)).collect()
}

/// The settings that can switch the VPN on.
const TUNNEL_PATHS: [&str; 3] = ["tunnel.enabled", "tunnel.apps", "tunnel.apps_mode"];

/// When a `--set` touches the VPN and the node would start with the VPN on, the session is checked before the
/// run does anything else: a refusal leaves the settings file as it is. A run without such a `--set` is not checked.
pub(super) fn check_wish(
    source: &ConfigSource,
    cli: &CliOverrides,
    check: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    if !cli
        .set_fields
        .iter()
        .any(|f| TUNNEL_PATHS.contains(&f.path()))
    {
        return Ok(());
    }
    let mut settings = stored(source);
    cli.apply(&mut settings);
    match settings.process.tunnel_wish() {
        true => check(),
        false => Ok(()),
    }
}

/// The settings in the file, or the defaults when there is no usable file.
fn stored(source: &ConfigSource) -> Settings {
    match source {
        ConfigSource::File { path, .. } => match load_config_file(path) {
            LoadedConfigFile::Parsed(p) => p.settings,
            _ => Settings::default(),
        },
        _ => Settings::default(),
    }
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
#[path = "set_tests.rs"]
mod tests;
