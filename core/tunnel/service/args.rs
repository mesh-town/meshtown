//! Arguments of `tunnel-service`: `run` is the line the service manager starts, `install` sets the service up
//! for one user.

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
        /// The SID of the user who may use the service.
        #[arg(long, value_name = "SID", value_parser = sid)]
        user: String,
    },
}

fn sid(text: &str) -> Result<String, String> {
    if !is_sid(text) {
        return Err("not a SID".to_string());
    }
    Ok(text.to_string())
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
