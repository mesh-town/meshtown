//! The entry of the `tunnel-service` subcommand: `run` for the service manager, `install` for the window that
//! asks for administrator rights. Only on Windows.

use super::args::ServiceCommand;

/// What is said off Windows.
#[cfg(not(windows))]
const ONLY_WINDOWS: &str = "the tunnel service is only on Windows";

#[cfg(windows)]
pub(crate) async fn run_command(command: ServiceCommand) -> anyhow::Result<()> {
    match command {
        ServiceCommand::Run => super::scm::run().await,
        ServiceCommand::Install { user } => install(user).await,
    }
}

/// The calls of the service manager block, so they run off the runtime threads.
#[cfg(windows)]
async fn install(user: String) -> anyhow::Result<()> {
    let done = crate::node::output::spawn_blocking(move || {
        let mut sys = super::install_sys::Sys::new()?;
        super::install::install(&mut sys, &user)
    });
    done.await?
}

#[cfg(not(windows))]
pub(crate) async fn run_command(command: ServiceCommand) -> anyhow::Result<()> {
    let _ = command;
    anyhow::bail!(ONLY_WINDOWS)
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
