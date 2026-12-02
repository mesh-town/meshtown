//! The command line of the `network` group: the parsed types.

/// `network` and its action.
#[derive(clap::Args)]
pub(crate) struct NetworkArgs {
    #[command(subcommand)]
    pub(crate) cmd: NetworkCmd,
}

#[derive(clap::Subcommand)]
pub(crate) enum NetworkCmd {
    /// List the towns of this computer
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown network list")]
    List,
    /// Create a town with this computer as its admin. This computer stays in its other towns.
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown network create [--raw] [--key-only] <NAME>…")]
    Create {
        /// A town name, words separated by spaces: `meshtown network create our game`.
        #[arg(value_name = "NAME", help_heading = "Options")]
        label: Vec<String>,
        /// Print the town key as mesh2-…, not as words.
        #[arg(long)]
        raw: bool,
        /// Print only a new town key. The command adds no town. Mesh Town does not need to run. The first admin of the town is the computer that uses the settings file (see --config). If there is no settings file, the command creates it.
        #[arg(long)]
        key_only: bool,
    },
    /// Print the key of the town, to hand to a person who joins with it
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown network key [--raw]")]
    Key {
        /// Print the town key as mesh2-…, not in the form from the settings file.
        #[arg(long)]
        raw: bool,
    },
    /// Show what a key or an invite is: the town name, its id and where it leads
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown network inspect <KEY_OR_INVITE>")]
    Inspect {
        /// A town key (words or mesh2-…) or an invite.
        #[arg(value_name = "KEY_OR_INVITE", help_heading = "Options")]
        text: String,
    },
    /// Delete the town for everyone (admins only)
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown network delete --yes [--net <TOWN>]")]
    Delete,
}
