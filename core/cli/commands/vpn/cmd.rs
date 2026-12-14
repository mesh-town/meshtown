//! The command line of the `vpn` group: the parsed types.

/// `vpn` and its group.
#[derive(clap::Args)]
pub(crate) struct VpnArgs {
    #[command(subcommand)]
    pub(crate) cmd: VpnCmd,
}

#[derive(clap::Subcommand)]
pub(crate) enum VpnCmd {
    /// Switch the VPN on. On Linux this installs the VPN service with sudo when it is not installed.
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown vpn on")]
    On,
    /// Switch the VPN off
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown vpn off")]
    Off,
    /// Show the state of the VPN
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown vpn status [--json]")]
    Status,
    /// Show and change the apps that the VPN sends through Mesh Town
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown vpn apps <COMMAND>")]
    Apps(AppsArgs),
}

/// `vpn apps` and its action.
#[derive(clap::Args)]
pub(crate) struct AppsArgs {
    #[command(subcommand)]
    pub(crate) cmd: AppsCmd,
}

#[derive(clap::Subcommand)]
pub(crate) enum AppsCmd {
    /// Show the list of apps and the VPN mode
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown vpn apps list [--town <TOWN>] [--json]")]
    List,
    /// Add apps to the list. An app that is in the list already stays as it is.
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown vpn apps add <APP>... [--town <TOWN>] [--json]")]
    Add {
        /// The program file name of an app (for example firefox.exe or firefox) or its full path. Letter case does not matter.
        #[arg(value_name = "APP", required = true, help_heading = "Options")]
        apps: Vec<String>,
    },
    /// Remove apps from the list
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown vpn apps remove <APP>... [--town <TOWN>] [--json]")]
    Remove {
        /// The program file name of an app (for example firefox.exe or firefox) or its full path. Letter case does not matter.
        #[arg(value_name = "APP", required = true, help_heading = "Options")]
        apps: Vec<String>,
    },
}
