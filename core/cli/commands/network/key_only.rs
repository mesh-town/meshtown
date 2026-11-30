//! `network create --key-only`: prints a new network key whose root, the first admin, is the node identity of the
//! settings file (the same identity `run` takes from it). It needs no running node.

use std::path::Path;

use crate::config::config_file::{
    self, ConfigSource, LoadedConfigFile, ParsedConfigFile, SecretRead,
};
use crate::members::network_key::{
    format_managed_key, managed_key_with_label, normalize_label, NetworkKey,
};
use crate::members::words::generate_tail;
use crate::node::output::NET_NAME;
use crate::transport::net::PeerId;

/// Prints one key line: the words form by default, the machine form `mesh2-…` with `--raw`.
pub(super) fn key_only(label: &[String], raw: bool, config: Option<&Path>) -> anyhow::Result<()> {
    crate::node::output::log_to_stderr();
    let root = node_identity(config, super::super::now_unix())?;
    println!("{}", new_key(label, raw, &root)?);
    Ok(())
}

fn new_key(label: &[String], raw: bool, root: &PeerId) -> anyhow::Result<String> {
    let label = match label.is_empty() {
        true => None,
        false => Some(normalize_label(&label.join(" "))?),
    };
    match raw {
        true => Ok(managed_key_with_label(
            label.as_deref(),
            &NetworkKey::generate()?.to_bytes(),
            root,
        )),
        false => Ok(format_managed_key(
            label.as_deref(),
            &generate_tail()?,
            root,
        )),
    }
}

/// The node identity of the settings file; a missing file is created, the way the first `run` does it.
fn node_identity(config: Option<&Path>, now: u64) -> anyhow::Result<PeerId> {
    let env = config_file::current_env();
    match config_file::resolve_config_source(config, &env.as_path_env()) {
        ConfigSource::File { path, .. } => identity_at(&path, now),
        ConfigSource::Nowhere(why) => {
            anyhow::bail!("There is no folder for the settings file: {why}")
        }
        ConfigSource::Disabled => {
            anyhow::bail!("The settings file is disabled.")
        }
    }
}

fn identity_at(path: &Path, now: u64) -> anyhow::Result<PeerId> {
    match config_file::load_config_file(path) {
        LoadedConfigFile::Parsed(p) => {
            warn_loose_dir(path);
            parsed_identity(path, p)
        }
        LoadedConfigFile::Absent => create_identity(path, now),
        LoadedConfigFile::Unreadable(why) | LoadedConfigFile::Invalid(why) => {
            anyhow::bail!("Mesh Town cannot use the settings file: {why}")
        }
    }
}

/// Prints the warning of `loose_dir_warning` to stderr: stdout carries the key alone.
fn warn_loose_dir(file: &Path) {
    if let Some(warning) = loose_dir_warning(file) {
        eprintln!("{warning}");
    }
}

/// A warning when the directory of the settings file is open to more than its owner (Unix only).
#[cfg(unix)]
fn loose_dir_warning(file: &Path) -> Option<String> {
    use std::os::unix::fs::PermissionsExt;
    let dir = file.parent().filter(|d| !d.as_os_str().is_empty())?;
    let mode = std::fs::metadata(dir).ok()?.permissions().mode() & 0o777;
    (mode & 0o077 != 0).then(|| {
        format!(
            "Warning: other users can access the folder {} (mode 0{mode:o}). The folder holds the secret key of this computer. Set its mode to 0700.",
            dir.display()
        )
    })
}

#[cfg(not(unix))]
fn loose_dir_warning(_file: &Path) -> Option<String> {
    None
}

fn parsed_identity(path: &Path, p: ParsedConfigFile) -> anyhow::Result<PeerId> {
    match p.secret {
        SecretRead::Valid(secret) => Ok(secret.peer_id()),
        SecretRead::Missing | SecretRead::Bad(_) => anyhow::bail!(
            "The settings file {} does not have a key for this computer yet. Start {NET_NAME} once with `{} run`. Then run `{} network create --key-only` again.",
            path.display(),
            crate::cli::program_name::program_name(),
            crate::cli::program_name::program_name()
        ),
    }
}

fn create_identity(path: &Path, now: u64) -> anyhow::Result<PeerId> {
    let fresh = config_file::create_fresh(path, now, |_| {})?;
    if let Err(e) = fresh.saved {
        anyhow::bail!(
            "Mesh Town could not save the settings file {}: {e:?}",
            path.display()
        );
    }
    Ok(fresh.secret.peer_id())
}

#[cfg(test)]
#[path = "key_only_tests.rs"]
mod tests;
