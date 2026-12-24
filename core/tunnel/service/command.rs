//! The entry of the `tunnel-service` subcommand: `run` for the service manager, `install` for the window that
//! asks for administrator rights, `release` for the user who wants the VPN apps back online, `uninstall` on Windows
//! for the administrator who removes the service. Windows, macOS and Linux.

use super::args::ServiceCommand;

/// What is said where the service is not there.
#[cfg(not(windows))]
#[allow(dead_code)]
pub(crate) const NOT_HERE: &str = "the tunnel service is only on Windows, macOS and Linux";

/// What `release` says for the service's answer: the line to print, or why the service could not be reached.
pub(crate) fn release_outcome(
    answer: anyhow::Result<crate::tunnel::client::Reply>,
) -> anyhow::Result<&'static str> {
    match answer {
        Ok(_) => Ok(RELEASED),
        Err(e) => match e.to_string().strip_prefix(REFUSED) {
            Some(why) => anyhow::bail!("the VPN service refused to lift the protection: {why}"),
            None => anyhow::bail!("cannot reach the VPN service: {e:#}"),
        },
    }
}

/// How `parse_reply` words an `error` answer: the service was reached and said no.
const REFUSED: &str = "the helper refused: ";

const RELEASED: &str = "The VPN apps can go online again.";

#[cfg(windows)]
pub(crate) async fn run_command(command: ServiceCommand) -> anyhow::Result<()> {
    match command {
        ServiceCommand::Run => super::windows::scm::run().await,
        ServiceCommand::Install { user } => install(user).await,
        ServiceCommand::Release => release().await,
        ServiceCommand::Uninstall => uninstall().await,
    }
}

/// Asks the running service, as the user and without a window, to lift the hold.
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
async fn release() -> anyhow::Result<()> {
    let answer = crate::tunnel::elevate::service_ask(crate::tunnel::client::Cmd::Release).await;
    println!("{}", release_outcome(answer)?);
    Ok(())
}

/// The calls of the service manager block, so they run off the runtime threads.
#[cfg(windows)]
async fn install(user: String) -> anyhow::Result<()> {
    let done = crate::node::output::spawn_blocking(move || {
        let mut sys = super::windows::install_sys::Sys::new()?;
        super::install::install(&mut sys, &user)
    });
    done.await?
}

/// Removes the service; the calls of the service manager block, so they run off the runtime threads.
#[cfg(windows)]
async fn uninstall() -> anyhow::Result<()> {
    let done = crate::node::output::spawn_blocking(move || {
        let mut sys = super::windows::uninstall_sys::Sys::new()?;
        println!("{}", super::uninstall::uninstall(&mut sys)?);
        Ok(())
    });
    done.await?
}

#[cfg(target_os = "linux")]
use super::linux::install as unix_install;
#[cfg(target_os = "macos")]
use super::mac::install as unix_install;

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) async fn run_command(command: ServiceCommand) -> anyhow::Result<()> {
    match command {
        ServiceCommand::Run => super::unix::serve::run().await,
        ServiceCommand::Install { user } => unix_install::install(&user),
        ServiceCommand::Release => release().await,
        ServiceCommand::Uninstall => unix_install::uninstall(),
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub(crate) async fn run_command(command: ServiceCommand) -> anyhow::Result<()> {
    let _ = command;
    anyhow::bail!(NOT_HERE)
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
