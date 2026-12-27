//! Embedded entry of the core: runs the node as `meshtown run --config <path>` does, for a host program that
//! owns the process (an app shell). It stops when the caller's future completes, not on an OS signal.
//! It does not install the early stop signal, does not set up the console and never ends the process.
//! It raises the open-files limit of the process, as `run` does: hole punching opens hundreds of sockets.

use std::future::Future;
use std::path::Path;

use clap::FromArgMatches;

use crate::cli::args::{Cli, CliCommand};
use crate::node::host::signal::{clear_stop_request, request_stop, set_embedded};

/// Runs the node with the settings file `config` until `stop` completes, then stops it and returns.
/// One node per process: call it again only after the earlier call returned.
pub async fn run(
    config: &Path,
    stop: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    clear_stop_request();
    set_embedded(true);
    crate::node::fd_limit::report(crate::node::fd_limit::raise());
    let result = run_inner(config, stop).await;
    set_embedded(false);
    result
}

async fn run_inner(
    config: &Path,
    stop: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    let args = [
        std::ffi::OsStr::new("meshtown"),
        std::ffi::OsStr::new("run"),
        std::ffi::OsStr::new("--config"),
        config.as_os_str(),
    ];
    let matches = Cli::command().try_get_matches_from(args)?;
    let cli = Cli::from_arg_matches(&matches)?;
    let CliCommand::Run(run_args) = cli.command else {
        anyhow::bail!("the run command was not parsed");
    };
    let sub = matches.subcommand_matches("run").expect("run subcommand");
    let waiter = crate::node::output::spawn(async move {
        stop.await;
        request_stop();
    });
    let result =
        crate::cli::commands::run_node_command(run_args.with_globals(&cli.globals), sub).await;
    waiter.abort();
    // Wait until the waiter is gone: it must not call `request_stop` after the next `run` cleared the request.
    let _ = waiter.await;
    result
}

#[cfg(test)]
#[path = "embed_tests.rs"]
mod tests;
