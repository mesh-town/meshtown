//! Starts the Shadowsocks server of the process when the settings ask for it.

use tokio::task::JoinHandle;

use crate::config::config_file::RunConfig;
use crate::node::output::say;
use crate::proxy::{ProxyFace, ProxyFront};
use crate::web_gui::WebOptions;

/// The server lives until the process ends. Problems go to the log; the node runs on without the server.
pub(super) fn start_shadowsocks(
    run_config: &RunConfig,
    front: Option<&ProxyFront>,
) -> Option<JoinHandle<()>> {
    let process = &run_config.effective_settings.process;
    if !process.shadowsocks_enabled {
        return None;
    }
    let Some(dir) = WebOptions::for_run(run_config).token_dir else {
        say("shadowsocks", "no config file, server is off");
        return None;
    };
    let face = match front {
        Some(front) => front.face(),
        None => {
            say("shadowsocks", "SOCKS5 proxy is off, phones cannot connect");
            tokio::sync::watch::channel(ProxyFace::OFF).1
        }
    };
    match crate::shadowsocks::spawn_server(process.shadowsocks_port, dir, face) {
        Ok(task) => Some(task),
        Err(e) => {
            say("shadowsocks", format!("server is off: {e:#}"));
            None
        }
    }
}

#[cfg(test)]
#[path = "shadowsocks_start_tests.rs"]
mod tests;
