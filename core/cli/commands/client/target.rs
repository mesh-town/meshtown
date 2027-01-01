//! How the console subcommands connect to a running node: where to go (settings file, port,
//! token); the HTTP/1.0 client itself is `web_gui::probe`. A refused connection is named separately
//! (`NotRunning`) — then the command writes to disk itself.

use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use super::api_error;
use crate::cli::exit::NotRunning;
use crate::config::config_file::{self, ConfigSource, LoadedConfigFile, Settings};
use crate::web_gui::probe;
pub(crate) use crate::web_gui::probe::LinkError;
use crate::web_gui::TOKEN_FILE_NAME;

const TIMEOUT: Duration = Duration::from_secs(5);
/// One read of a streamed reply. It is longer than the time that the node gives a member to answer.
pub(super) const STREAM_TIMEOUT: Duration = Duration::from_secs(40);

/// Where to go: the settings file, its directory (where `web-token` and `web-password` also live) and the page port.
pub(crate) struct Target {
    pub(crate) path: PathBuf,
    pub(crate) dir: PathBuf,
    pub(crate) port: u16,
    /// Whether the settings file was named with `--config` or `MESHTOWN_CONFIG`.
    pub(crate) config_given: bool,
}

impl Target {
    /// The settings file is the same as for `config path`; the port is `--web-port`, otherwise `web.port` from the file, otherwise the default.
    pub(crate) fn resolve(
        config: Option<PathBuf>,
        web_port: Option<u16>,
    ) -> Result<Target, String> {
        let config_given = config.is_some();
        let env = config_file::current_env();
        let source = config_file::resolve_config_source(config.as_deref(), &env.as_path_env());
        let path = match source {
            ConfigSource::File { path, .. } => path,
            ConfigSource::Nowhere(why) => {
                return Err(format!("There is no folder for the settings file: {why}"))
            }
            ConfigSource::Disabled => return Err("The settings file is disabled.".into()),
        };
        let dir = match path.parent() {
            Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => PathBuf::from("."),
        };
        let port = web_port.unwrap_or_else(|| file_port(&path));
        Ok(Target {
            path,
            dir,
            port,
            config_given,
        })
    }

    /// The permanent token from `web-token`; if there is no file, it is empty (the node will refuse, not us).
    pub(crate) fn token(&self) -> String {
        let text = std::fs::read_to_string(self.dir.join(TOKEN_FILE_NAME)).unwrap_or_default();
        text.trim().to_string()
    }

    pub(crate) fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<&str>,
    ) -> Result<(u16, String), LinkError> {
        call(self.port, &self.token(), method, path, body)
    }

    /// A failed call as an error for the command.
    pub(crate) fn link_error(&self, e: LinkError) -> anyhow::Error {
        match e {
            LinkError::NotRunning => anyhow::Error::new(NotRunning { port: self.port }),
            LinkError::NotProven => api_error::not_proven(self.port, self.config_given),
            other => other.into_error(),
        }
    }

    /// `GET path` with a body that is read as it arrives.
    pub(crate) fn stream(&self, path: &str) -> Result<(u16, Box<dyn Read>), LinkError> {
        probe::stream_within(STREAM_TIMEOUT, self.port, &self.token(), path)
    }
}

fn file_port(path: &std::path::Path) -> u16 {
    match config_file::load_config_file(path) {
        LoadedConfigFile::Parsed(p) => p.settings.process.web_port,
        _ => Settings::default().process.web_port,
    }
}

/// One request to the node: the response code and the body. `Host` and `Origin` are `127.0.0.1:<port>`, the token is in the header.
fn call(
    port: u16,
    token: &str,
    method: &str,
    path: &str,
    body: Option<&str>,
) -> Result<(u16, String), LinkError> {
    probe::call_within(TIMEOUT, port, token, method, path, body)
}
