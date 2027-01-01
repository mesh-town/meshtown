//! The clap definitions of the app: `Cli`, `CliCommand` and the helpers `is_flag_typed`/`toggle_from_flag_pair`
//! that tell a typed flag from a default.
//! It does not execute subcommands; that is `commands`.

use super::globals::Globals;
use super::help::{
    has_tray, rename_commands, root_help, sub_help_flag, with_program_name, HELP, HELP_HINT,
    HELP_ORDER,
};
use super::help_globals::hide_refused_globals;
use crate::cli::program_name::program_name;
use clap::parser::ValueSource;
use clap::{ArgAction, ArgMatches, CommandFactory, Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "meshtown",
    version = env!("MESHTOWN_BUILD_VERSION"),
    about = "Reach the services on your devices from anywhere, through a private group of computers. Mesh Town needs no port forwarding, no central server and no accounts.",
    help_template = HELP,
    override_usage = "meshtown [COMMAND]",
    subcommand_help_heading = "Commands",
    next_help_heading = "Options",
    disable_help_flag = true,
    disable_version_flag = true,
    disable_help_subcommand = true,
    // `tun2proxy` turns on clap's `wrap_help`; 0 keeps the help lines unwrapped, as they are written.
    term_width = 0
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: CliCommand,
    #[command(flatten)]
    pub(crate) globals: Globals,
    // `global = true` on `-h` is required: without it `meshtown run --help` fails with
    // "unexpected argument '--help' found", because the subcommand's own help template cancels
    // its own `-h`. `-V` can't be global: clap 4.6.7 panics at build
    // ("Command run: `ArgAction::Version` used without providing Command::version"), so
    // the version stays on the root only.
    /// Show help. For help on one command, run: meshtown run --help
    #[arg(short, long, global = true, action = ArgAction::Help)]
    help: Option<bool>,
    /// Show version
    #[arg(short = 'V', long, action = ArgAction::Version)]
    version: Option<bool>,
}

impl Cli {
    /// Describes the command line for parsing and help. A wrapper over the derived `command()`:
    /// every subcommand has its own `-h, --help` line ("Show help") last in the
    /// "Options:" section; at the top `-h` and `-V` are also last. This method owns the name: it shadows
    /// the method of the same name on `CommandFactory`, so `Cli::command()` gives this layout everywhere.
    pub(crate) fn command() -> clap::Command {
        let cmd = <Self as CommandFactory>::command()
            .mut_arg("help", |a| {
                a.display_order(HELP_ORDER)
                    .help(with_program_name(HELP_HINT, program_name()))
            })
            .mut_arg("version", |a| a.display_order(HELP_ORDER + 1));
        let cmd = rename_commands(cmd, program_name());
        let mut cmd = with_help_flags(cmd);
        cmd.build();
        let cmd = hide_refused_globals(cmd);
        let text = root_help(&cmd, has_tray());
        cmd.override_help(text)
    }
}

/// Gives every subcommand, nested ones too, its own `-h, --help` line.
fn with_help_flags(cmd: clap::Command) -> clap::Command {
    let names: Vec<String> = cmd
        .get_subcommands()
        .map(|c| c.get_name().to_string())
        .collect();
    names.iter().fold(cmd, |cmd, name| {
        cmd.mut_subcommand(name, |sub| with_help_flags(sub).arg(sub_help_flag()))
    })
}

// `Run` has twenty-odd flags; the value is created once per process, so its size doesn't matter.
#[allow(clippy::large_enum_variant)]
#[derive(Subcommand)]
pub(crate) enum CliCommand {
    /// Start Mesh Town with its icon next to the clock
    #[cfg(feature = "gui")]
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown tray [OPTIONS] [-- RUN_OPTIONS…]")]
    Tray(crate::tray::app::tray_role::TrayArgs),
    /// Run Mesh Town in this window, without an icon
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown run [OPTIONS]")]
    Run(crate::cli::commands::RunArgs),
    /// Join a town with a member's invite or a town key
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown join [--timeout <SECONDS>] <INVITE_OR_KEY>")]
    Join(crate::cli::commands::JoinArgs),
    /// Show the towns of the running Mesh Town and whether they are online
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown status [--wait-online [--timeout <SECONDS>]]")]
    Status(crate::cli::commands::StatusArgs),
    /// Stop the running Mesh Town
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown stop")]
    Stop(crate::cli::commands::StopArgs),
    /// Print a single-use invite to the town, to hand to one person
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown invite [--for <NOTE>]")]
    Invite(crate::cli::commands::InviteArgs),
    /// Leave the town. Mesh Town keeps the town files in a folder on this computer
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown leave --yes")]
    Leave(crate::cli::commands::LeaveArgs),
    // group: access
    /// Show or change who can reach the Mesh Town page and proxy
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown access [COMMAND]")]
    Access(crate::cli::commands::access::AccessArgs),
    // group: config
    /// Show and change the settings, in the running Mesh Town or in the settings file
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown config <COMMAND>")]
    Config(crate::cli::commands::config::ConfigArgs),
    // group: vpn
    /// Switch the VPN on and off, show its state, and change the apps that it sends through Mesh Town
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown vpn <COMMAND>", name = "vpn", alias = "tunnel")]
    Vpn(crate::cli::commands::vpn::VpnArgs),
    // group: member
    /// List the members of the town. Accept, remove or block a member, or make a member an admin.
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown member <COMMAND>")]
    Member(crate::cli::commands::member::MemberArgs),
    // group: town
    /// Manage the towns of this computer: list, create, show a key, inspect a key, delete.
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown town <COMMAND>", name = "town", alias = "network")]
    Network(crate::cli::commands::town::NetworkArgs),
    /// Remove the Mesh Town page password, sign everyone out and print a one-time sign-in link
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown password reset [--config <PATH>] [--web-port <PORT>]")]
    Password {
        /// What to do with the password. The only action is `reset`.
        #[arg(
            value_name = "ACTION",
            value_enum,
            hide_possible_values = true,
            help_heading = "Options"
        )]
        action: PasswordAction,
    },
    /// Open the Mesh Town page in the browser, or print a sign-in link
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "meshtown open [--print] [--config <PATH>] [--web-port <PORT>]")]
    Open {
        /// Do not start a browser. The command always prints the link.
        #[arg(long)]
        print: bool,
    },
    /// The system-wide tunnel's helper, started by the node with administrator rights
    #[cfg(feature = "tunnel")]
    #[command(hide = true, help_template = HELP, next_help_heading = "Options", override_usage = "meshtown tunnel-helper --state <PATH> (--socks <PORT> --parent <PID> --control <PORT> --token-file <PATH> | --restore)")]
    TunnelHelper(crate::tunnel::HelperArgs),
    /// The password window of the service install, in a process of its own that the node can end
    #[cfg(all(feature = "tunnel", target_os = "macos"))]
    #[command(hide = true, help_template = HELP, next_help_heading = "Options", override_usage = "meshtown tunnel-prompt [--update]")]
    TunnelPrompt {
        /// The service is replaced because the app has a newer version.
        #[arg(long)]
        update: bool,
    },
    /// The system-wide tunnel's service: `run` is what the service manager starts, `install` sets it up
    #[cfg(feature = "tunnel")]
    #[cfg_attr(not(any(target_os = "macos", target_os = "linux")), command(hide = true, help_template = HELP, next_help_heading = "Options", override_usage = "meshtown tunnel-service (run | install --user <SID> | release | uninstall)"))]
    #[cfg_attr(any(target_os = "macos", target_os = "linux"), command(hide = true, help_template = HELP, next_help_heading = "Options", override_usage = "meshtown tunnel-service (run | install --user <UID> | release | uninstall)"))]
    TunnelService(crate::tunnel::service::args::ServiceArgs),
}

/// The only action on the page password.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum PasswordAction {
    Reset,
}

/// Whether a flag was typed by a person (rather than taken from a default). The identifier is the field name, not `--flag`.
pub(crate) fn is_flag_typed(m: &ArgMatches, id: &str) -> bool {
    matches!(m.value_source(id), Some(ValueSource::CommandLine))
}

/// The pair "--x / --no-x": if the first was typed — Some(true), the second — Some(false), neither — None.
/// `overrides_with` leaves `true` only on the one typed last.
pub(crate) fn toggle_from_flag_pair(on: bool, off: bool) -> Option<bool> {
    if off {
        Some(false)
    } else if on {
        Some(true)
    } else {
        None
    }
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
