//! The command line of the `member` group: the parsed types.

/// `member` and its action.
#[derive(clap::Args)]
pub(crate) struct MemberArgs {
    #[command(subcommand)]
    pub(crate) cmd: MemberCmd,
}

#[derive(clap::Subcommand)]
pub(crate) enum MemberCmd {
    /// List the members of the town. Show which members are online and which computers wait to join.
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown member list [--town <TOWN>] [--json]")]
    List,
    /// Print the log of a member's device, if that member lets you read it
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown member log <MEMBER> [--town <TOWN>]")]
    Log {
        /// The member. Give the name in any letter case, or the first 4 or more characters of the id from `member list`.
        #[arg(value_name = "MEMBER", help_heading = "Options")]
        member: String,
    },
    /// Accept a member who waits to join (admins only)
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown member admit <MEMBER> [--town <TOWN>] [--json]")]
    Admit {
        /// The member. Give the name in any letter case, or the first 4 or more characters of the id from `member list`.
        #[arg(value_name = "MEMBER", help_heading = "Options")]
        member: String,
    },
    /// Remove a member from the town for everyone (admins only)
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown member exclude <MEMBER> [--reason <TEXT>] [--town <TOWN>] [--json]")]
    Exclude {
        /// The member. Give the name in any letter case, or the first 4 or more characters of the id from `member list`.
        #[arg(value_name = "MEMBER", help_heading = "Options")]
        member: String,
        /// The reason for the removal, up to 80 characters. The member and the admins can see it.
        #[arg(long, value_name = "TEXT")]
        reason: Option<String>,
    },
    /// Cancel the removal of a member (admins only)
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown member unexclude <MEMBER> [--town <TOWN>] [--json]")]
    Unexclude {
        /// The member. Give the name in any letter case, or the first 4 or more characters of the id from `member list`.
        #[arg(value_name = "MEMBER", help_heading = "Options")]
        member: String,
    },
    /// Refuse connections with a member on this computer only
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown member block <MEMBER> [--town <TOWN>] [--json]")]
    Block {
        /// The member. Give the name in any letter case, or the first 4 or more characters of the id from `member list`.
        #[arg(value_name = "MEMBER", help_heading = "Options")]
        member: String,
    },
    /// Allow connections with a blocked member again
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown member unblock <MEMBER> [--town <TOWN>] [--json]")]
    Unblock {
        /// The member. Give the name in any letter case, or the first 4 or more characters of the id from `member list`.
        #[arg(value_name = "MEMBER", help_heading = "Options")]
        member: String,
    },
    /// Make a member an admin, or take the admin role from a member (admins only)
    #[command(help_template = crate::cli::args::HELP, next_help_heading = "Options", override_usage = "meshtown member admin <MEMBER> [--revoke] [--town <TOWN>] [--json]")]
    Admin {
        /// The member. Give the name in any letter case, or the first 4 or more characters of the id from `member list`.
        #[arg(value_name = "MEMBER", help_heading = "Options")]
        member: String,
        /// Take the admin role from the member instead of giving it.
        #[arg(long)]
        revoke: bool,
    },
}

impl MemberCmd {
    /// The member the action is about; `None` for `list`.
    pub(crate) fn member(&self) -> Option<&str> {
        match self {
            MemberCmd::List => None,
            MemberCmd::Log { member }
            | MemberCmd::Admit { member }
            | MemberCmd::Exclude { member, .. }
            | MemberCmd::Unexclude { member }
            | MemberCmd::Block { member }
            | MemberCmd::Unblock { member }
            | MemberCmd::Admin { member, .. } => Some(member),
        }
    }

    /// The word of the command and of the route `members/<word>`.
    pub(crate) fn verb(&self) -> &'static str {
        match self {
            MemberCmd::List => "list",
            MemberCmd::Log { .. } => "log",
            MemberCmd::Admit { .. } => "admit",
            MemberCmd::Exclude { .. } => "exclude",
            MemberCmd::Unexclude { .. } => "unexclude",
            MemberCmd::Block { .. } => "block",
            MemberCmd::Unblock { .. } => "unblock",
            MemberCmd::Admin { .. } => "admin",
        }
    }
}
