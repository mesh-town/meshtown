//! Command-line flags of the demo node (`Args`) and the `FileState`/`IdentityMode` enums.

use clap::{Parser, ValueEnum};

use crate::managed::DemoRole;

// ============================================================================================
// Flags
// ============================================================================================

#[derive(Parser, Debug)]
#[command(
    name = "web_demo",
    about = "Demo node for manual and automated checks of the page"
)]
pub(crate) struct Args {
    #[arg(long, default_value_t = 7777)]
    pub(crate) port: u16,
    /// Fixed token instead of a random one (for acceptance scripts).
    #[arg(long)]
    pub(crate) token: Option<String>,
    /// Seed of the demo data generator; 0 is treated as 1.
    #[arg(long, default_value_t = 1)]
    pub(crate) seed: u64,
    /// Multiplier of the model-time rate (one model second = 200 ms real time / fast).
    #[arg(long, default_value_t = 1.0)]
    pub(crate) fast: f64,
    /// Corrupts the settings file in a given way (for checking file.state/file.message).
    #[arg(long, value_enum)]
    pub(crate) file_state: Option<FileState>,
    /// path[=value] — overrides a settings field from the CLI, like a real node; repeatable.
    #[arg(long = "cli-override")]
    pub(crate) cli_override: Vec<String>,
    /// Do not create a network, peers or domains — a demo without a connected network.
    #[arg(long)]
    pub(crate) no_network: bool,
    /// How many of the two demo peers (counting from the end of the list) to report as offline (`online: false`).
    #[arg(long, default_value_t = 0)]
    pub(crate) offline_peers: u64,
    /// This computer is kept out of the network: `members.admission_refused` is true in the snapshot.
    #[arg(long)]
    pub(crate) admission_refused: bool,
    /// How many of the two demo peers (counting from the end of the list) do not offer an exit (`exit: false`).
    #[arg(long, default_value_t = 0)]
    pub(crate) no_exit_peers: u64,
    /// `transport.dht.joined` in the snapshot (demo-only, for web-check).
    #[arg(long)]
    pub(crate) dht_joined: bool,
    /// `transport.dht.nodes` in the snapshot (demo-only, for web-check); meaningful with `--dht-joined`.
    #[arg(long, default_value_t = 0)]
    pub(crate) dht_nodes: u64,
    #[arg(long, value_enum, default_value_t = IdentityMode::Persistent)]
    pub(crate) identity: IdentityMode,
    /// path — corrupts this settings field with a broken value from the table (repeatable).
    #[arg(long = "field-error")]
    pub(crate) field_error: Vec<String>,
    /// Capacity of the log ring; by default it is log.ring_lines from the settings file.
    #[arg(long)]
    pub(crate) ring_lines: Option<usize>,
    /// Start as a computer already banned from the network (`me_excluded` in the member list).
    #[arg(long)]
    pub(crate) me_excluded: bool,
    /// A node that asked to join waits in the list for an admin.
    #[arg(long)]
    pub(crate) members_pending: bool,
    /// Both demo peers are admins next to this computer (the creator and root).
    #[arg(long)]
    pub(crate) second_admin: bool,
    /// The role of this computer: `admin` is the creator and the only admin, `member` is an ordinary member
    /// and both demo peers are admins.
    #[arg(long, value_enum, default_value_t = RoleFlag::Admin)]
    pub(crate) role: RoleFlag,
    /// How many networks the page shows (1..=8); the extra ones are labelled `demo-network-2`, ...
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u8).range(1..=8))]
    pub(crate) nets: u8,
    /// The browser probe answers "seen": the page shows a browser that uses the proxy (the demo has no proxy).
    #[arg(long)]
    pub(crate) browser_connected: bool,
    /// Do not start the page at all — everything else is prepared as usual.
    #[arg(long)]
    pub(crate) no_web: bool,
    /// Read the page files from this directory on each request (development only; needs feature `ui-from-disk`).
    #[cfg(feature = "ui-from-disk")]
    #[arg(long)]
    pub(crate) ui_dir: Option<std::path::PathBuf>,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
#[value(rename_all = "kebab-case")]
pub(crate) enum RoleFlag {
    Admin,
    Member,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
#[value(rename_all = "kebab-case")]
pub(crate) enum FileState {
    Invalid,
    Unreadable,
    Readonly,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
#[value(rename_all = "snake_case")]
pub(crate) enum IdentityMode {
    Persistent,
    Declined,
    FileProblem,
    FilePreserved,
}

impl Args {
    pub(crate) fn demo_role(&self) -> DemoRole {
        match (self.role, self.second_admin) {
            (RoleFlag::Member, _) => DemoRole::Member,
            (RoleFlag::Admin, true) => DemoRole::SecondAdmin,
            (RoleFlag::Admin, false) => DemoRole::Root,
        }
    }
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
