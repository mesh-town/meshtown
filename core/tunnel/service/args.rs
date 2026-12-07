//! Arguments of `tunnel-service`: `run` is the line the service manager starts, `install` sets the service up
//! for one user, `release` lifts the hold on the VPN apps, `uninstall` (macOS and Linux) takes the service away.

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
use super::policy::is_sid;

#[derive(clap::Args, Clone, Debug)]
pub(crate) struct ServiceArgs {
    #[command(subcommand)]
    pub(crate) command: ServiceCommand,
}

#[derive(clap::Subcommand, Clone, Debug, PartialEq, Eq)]
pub(crate) enum ServiceCommand {
    /// Run as the service (the service manager starts this).
    Run,
    /// Install the service, let the user in, and start it.
    Install {
        /// The user who may use the service: a SID on Windows, a numeric user id on macOS and Linux.
        #[cfg_attr(not(any(target_os = "macos", target_os = "linux")), arg(long, value_name = "SID", value_parser = sid))]
        #[cfg_attr(any(target_os = "macos", target_os = "linux"), arg(long, value_name = "UID", value_parser = uid))]
        user: String,
    },
    /// Lift the hold that keeps the VPN apps offline while Mesh Town is stopped.
    Release,
    /// Stop the service and remove it with its data.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    Uninstall,
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn sid(text: &str) -> Result<String, String> {
    if !is_sid(text) {
        return Err("not a SID".to_string());
    }
    Ok(text.to_string())
}

/// A numeric user id; zero is left to `install`, which refuses it with the text for the person.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn uid(text: &str) -> Result<String, String> {
    match text.parse::<u32>() {
        Ok(_) => Ok(text.to_string()),
        Err(_) => Err("not a numeric user id".to_string()),
    }
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
