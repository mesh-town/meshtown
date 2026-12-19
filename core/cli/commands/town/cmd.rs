//! The command line of the `town` group: the parsed types.

/// `network` and its action.
#[derive(clap::Args)]
pub(crate) struct NetworkArgs {
    #[command(subcommand)]
    pub(crate) cmd: NetworkCmd,
}

#[derive(clap::Subcommand)]
pub(crate) enum NetworkCmd {
    /// List the towns of this computer
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown town list")]
    List,
    /// Create a town with this computer as its admin. This computer stays in its other towns.
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown town create [--show-key] [--raw] [--key-only] <NAME>…")]
    Create {
        /// A town name, words separated by spaces: `meshtown town create our game`.
        #[arg(value_name = "NAME", help_heading = "Options")]
        label: Vec<String>,
        /// Also print the town key. Keep it secret.
        #[arg(long)]
        show_key: bool,
        /// Also print the town key, as mesh2-…, not as words. Keep it secret.
        #[arg(long)]
        raw: bool,
        /// Print only a new town key. The command adds no town. Mesh Town does not need to run. The first admin of the town is the computer that uses the settings file (see --config). If there is no settings file, the command creates it.
        #[arg(long)]
        key_only: bool,
    },
    /// Print the town key. Keep it secret. To add a person, use an invite.
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown town key [--raw]")]
    Key {
        /// Print the town key as mesh2-…, not in the form from the settings file.
        #[arg(long)]
        raw: bool,
    },
    /// Show what a key or an invite is: the town name, its id and where it leads
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown town inspect <KEY_OR_INVITE>")]
    Inspect {
        /// A town key (words or mesh2-…) or an invite.
        #[arg(value_name = "KEY_OR_INVITE", help_heading = "Options")]
        text: String,
    },
    /// Delete the town for everyone (admins only)
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown town delete --yes [--town <TOWN>]")]
    Delete,
}
