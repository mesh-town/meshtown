//! Arguments of the `run` subcommand (see `start.rs`, `args/cli.rs`).

use crate::cli::args::Globals;

/// Arguments of the `run` subcommand, parsed by `clap`.
#[derive(clap::Args)]
pub(crate) struct RunArgs {
    /// Invite to a town: a string mesh-invite2-… from a running member. The invite works once. Or use the MESHTOWN_INVITE variable.
    /// Other users of this computer can see a command line. If this is a problem, use the variable.
    #[arg(
        long,
        env = "MESHTOWN_INVITE",
        hide_env = true,
        value_name = "TEXT",
        verbatim_doc_comment
    )]
    pub(crate) invite: Option<String>,
    /// Town key: a key in words, or mesh2-…. You can also set it with the MESHTOWN_KEY variable. Default: the key in the settings file. A key of another town adds that town to this computer.
    /// Other users of this computer can see a command line. If this is a problem, use the variable.
    #[arg(
        long,
        env = "MESHTOWN_KEY",
        hide_env = true,
        value_name = "KEY",
        verbatim_doc_comment
    )]
    pub(crate) key: Option<String>,
    /// The settings file: filled from the global `--config` by `with_globals`.
    #[arg(skip)]
    pub(crate) config: Option<std::path::PathBuf>,
    /// Do not read or write the settings file: only defaults and flags.
    #[arg(long)]
    pub(crate) no_config: bool,
    /// Add a site to your list, for example example.com. Mesh Town checks the site at startup. You can use this option more than once.
    #[arg(long = "site", value_name = "SITE")]
    pub(crate) initial_domains: Vec<String>,
    /// Port of the local proxy (SOCKS5 and HTTP) on 127.0.0.1. For the local network, use --socks-access. Default: 1080.
    #[arg(long, value_name = "PORT", value_parser = clap::value_parser!(u16).range(1024..))]
    pub(crate) socks_port: Option<u16>,
    /// Who can reach the proxy: `localhost` (this computer only) or `localnet` (the local network too).
    #[arg(long, value_name = "MODE", value_parser = crate::cli::commands::access::parse_access)]
    pub(crate) socks_access: Option<crate::config::config_file::ListenAccess>,
    /// Start the local proxy (SOCKS5 and HTTP).
    #[arg(long, overrides_with = "no_socks")]
    pub(crate) socks: bool,
    /// Do not start the local proxy (SOCKS5 and HTTP).
    #[arg(long, overrides_with = "socks")]
    pub(crate) no_socks: bool,
    /// Let other members open sites through this computer. This computer becomes an exit. Default: the value in the settings file, then on (off on Android).
    #[arg(long, overrides_with = "no_exit")]
    pub(crate) exit: bool,
    /// Do not let other members open sites through this computer.
    #[arg(long, overrides_with = "exit")]
    pub(crate) no_exit: bool,
    /// For tests. The site check marks the site as blocked and does not check it. The option does not block the site. You can use this option more than once.
    #[arg(long = "block-site", value_name = "SITE")]
    pub(crate) blocked_domains: Vec<String>,
    /// Change a setting for this run, once or more. Quote text that looks like JSON. With `tray`, set the proxy port with --socks-port, not with --set.
    #[arg(long = "set", value_name = "PATH=VALUE")]
    pub(crate) set: Vec<String>,
    /// The page port: filled from the global `--web-port` by `with_globals`.
    #[arg(skip)]
    pub(crate) web_port: Option<u16>,
}

impl RunArgs {
    /// Takes the settings file and the page port from the global options.
    pub(crate) fn with_globals(self, g: &Globals) -> RunArgs {
        RunArgs {
            config: g.config.clone(),
            web_port: g.web_port,
            ..self
        }
    }
}
