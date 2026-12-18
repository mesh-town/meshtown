//! Execution of the console subcommands: the `run` start here, the other commands in their own folders
//! (`access`, `network`, `config`) and files. Flag parsing is in `args`.
//! Here: building `CliOverrides` from flags, preparing the start of the config file and choosing the branch;
//! the branches themselves are `run_key` (with a key) and `run_nokey` (without a key);
//! the page and the node are in `crate::node::host`.
//!
//! - `browser` — starts the system browser on a URL
//! - `client` — the client side of a running node: where it is and one request to it
//! - `invite` — prints a single-use invite to the network
//! - `join` — joins a network on the running node or in the settings file
//! - `join_offline` — `join` when no node answers: writes the key into the settings file
//! - `leave` — leaves a network and removes its data
//! - `member` — the `member` group: the members of a network and what an admin does
//! - `open` — asks the node for a sign-in link and opens it
//! - `password` — resets the password of the node page
//! - `run_args` — the arguments of the `run` subcommand
//! - `run_invite` — joining by invite inside `run`
//! - `run_invite_addnet` — adds another network to the node from `run`
//! - `run_invite_seed` — the peers and sites a network added from the command line starts with
//! - `run_set` — checks every assignment of `run --set` before the start
//! - `status` — the networks of the running node and their state
//! - `stop` — stops the running node and waits until it is gone
//! - `vpn` — the `vpn` group: the VPN settings from the console

use crate::config::config_file::{self, CliOverrides, ConfigSource};
use crate::node::output::say;
use clap::parser::ValueSource;
use clap::ArgMatches;

use crate::cli::args::{is_flag_typed, toggle_from_flag_pair};

// group: access
pub(crate) mod access;
mod browser;
// group: config
mod client;
pub(crate) mod config;
pub(crate) mod invite;
pub(crate) mod join;
mod join_offline;
pub(crate) mod leave;
// group: member
pub(crate) mod member;
// group: network
pub(crate) mod network;
pub(crate) mod open;
pub(crate) mod password;
mod run_args;
mod run_invite;
mod run_invite_addnet;
mod run_invite_seed;
mod run_key;
mod run_nokey;
mod run_set;
pub(crate) mod status;
pub(crate) mod stop;
// group: vpn
pub(crate) mod vpn;
pub(crate) use invite::InviteArgs;
pub(crate) use join::JoinArgs;
pub(crate) use leave::LeaveArgs;
pub(crate) use run_args::RunArgs;
use run_invite::InviteUse;
use run_invite_addnet::{add_net_slot, plan_cli_key, KeyNet};
use run_key::run_with_key;
use run_nokey::run_without_key;
pub(crate) use status::StatusArgs;
pub(crate) use stop::StopArgs;

/// The `run` command: collects the flags into `CliOverrides`, prepares the config file and starts the node.
pub(crate) async fn run_node_command(args: RunArgs, m: &ArgMatches) -> anyhow::Result<()> {
    let overrides = build_overrides(m, &args)?;
    if args.no_config && is_flag_typed(m, "config") {
        anyhow::bail!("You cannot use --no-config and --config together. Remove one of them.");
    }
    let invited = args
        .invite
        .as_deref()
        .map(crate::invite::parse)
        .transpose()?;
    let source = resolve_source(args.no_config, args.config.as_deref());
    run_set::check_wish(&source, &overrides, vpn::check_session)?;
    let now = now_unix();
    let start = StartInput {
        domains: &args.initial_domains,
    };
    let (run, overrides, invited) = prepare_run(&start, overrides, invited, &source, now).await?;
    launch_prepared(args, overrides, run, invited).await
}

/// Starts the node from a prepared run: with the town key when one is set, otherwise without it.
async fn launch_prepared(
    args: RunArgs,
    overrides: CliOverrides,
    run: config_file::RunConfig,
    invited: Option<InviteUse>,
) -> anyhow::Result<()> {
    match run.effective_settings.net.network_key.clone() {
        Some(key_text) => {
            run_with_key(
                key_text,
                overrides,
                run,
                args.initial_domains,
                args.blocked_domains,
                invited,
            )
            .await
        }
        None if args.no_config => {
            anyhow::bail!(
                "There is no town key. Use --key, the MESHTOWN_KEY variable or the network.key field of {}. Or join with an invite: --invite \"<invite>\".",
                file_hint(&run.file_report)
            )
        }
        None => run_without_key(overrides, run, args.initial_domains, args.blocked_domains).await,
    }
}

/// What preparing a run needs from the command line: the domains typed.
struct StartInput<'a> {
    domains: &'a [String],
}

impl StartInput<'static> {
    /// `join` without a node: there are no typed domains.
    const JOIN: StartInput<'static> = StartInput { domains: &[] };
}

/// Prepares the main run: the settings file, the invite and `--key` of another network (each becomes a slot).
/// Returns the run, the flags for the main network and the invite that belongs to the main network.
async fn prepare_run(
    start: &StartInput<'_>,
    overrides: CliOverrides,
    invited: Option<crate::invite::ParsedInvite>,
    source: &ConfigSource,
    now: u64,
) -> anyhow::Result<(config_file::RunConfig, CliOverrides, Option<InviteUse>)> {
    let cli_key = overrides.network_key.clone();
    let key_net = plan_cli_key(source, cli_key.as_deref())?;
    let overrides = overrides_for_main(&overrides, &key_net);
    let mut run = config_file::prepare(source, &overrides, false, now)?;
    let typed = start.domains;
    let invited =
        run_invite::settle_invite(invited, cli_key.as_deref(), &mut run, typed, now).await?;
    let added = add_key_net(&key_net, cli_key.as_deref(), &run, start.domains, now)?;
    Ok((run, overrides, invited.filter(|_| !added)))
}

/// The flags for the main network: a key of another network is not the main one, it goes to a slot.
fn overrides_for_main(overrides: &CliOverrides, key_net: &KeyNet) -> CliOverrides {
    let mut main = overrides.clone();
    if matches!(key_net, KeyNet::Add | KeyNet::Existing | KeyNet::Unreadable) {
        main.network_key = None;
    }
    main
}

/// `--key` of another network: saves it as a network slot (one that is already saved is left as it is).
/// Returns whether the key belongs to a slot: then the invite's label and addresses are not for the main network.
fn add_key_net(
    key_net: &KeyNet,
    cli_key: Option<&str>,
    run: &config_file::RunConfig,
    domains: &[String],
    now: u64,
) -> anyhow::Result<bool> {
    if let (KeyNet::Add, Some(key)) = (key_net, cli_key) {
        add_net_slot(run, key, domains, &[], now)?;
    }
    if let (KeyNet::Unreadable, Some(key)) = (key_net, cli_key) {
        say_unreadable(key);
    }
    Ok(matches!(
        key_net,
        KeyNet::Add | KeyNet::Existing | KeyNet::Unreadable
    ))
}

/// Tells in the log that `--key` did not parse and no network was added.
fn say_unreadable(key: &str) {
    if let Err(e) = crate::members::network_key::parse_user_input(key) {
        say(
            "network",
            format!("The key from --key is not valid: {e:#}. Mesh Town did not add a town."),
        );
    }
}

/// Collects the `run` subcommand flags into `CliOverrides`: what the person didn't type stays `None`
/// (then the config file or the default decides), the `--x/--no-x` pairs are handled by `toggle_from_flag_pair`.
fn build_overrides(m: &ArgMatches, args: &RunArgs) -> anyhow::Result<CliOverrides> {
    Ok(CliOverrides {
        network_key: args.key.clone().filter(|_| {
            matches!(
                m.value_source("key"),
                Some(ValueSource::CommandLine | ValueSource::EnvVariable)
            )
        }),
        exit_enabled: toggle_from_flag_pair(args.exit, args.no_exit),
        socks_enabled: toggle_from_flag_pair(args.socks, args.no_socks),
        socks_port: args.socks_port.filter(|_| is_flag_typed(m, "socks_port")),
        socks_access: args
            .socks_access
            .filter(|_| is_flag_typed(m, "socks_access")),
        web_port: args.web_port.filter(|_| is_flag_typed(m, "web_port")),
        set_fields: run_set::set_fields(&args.set)?,
        ..CliOverrides::default()
    })
}

/// The source of the config file: disabled (`--no-config`) or the usual lookup by path/default.
fn resolve_source(no_config: bool, config: Option<&std::path::Path>) -> ConfigSource {
    if no_config {
        ConfigSource::Disabled
    } else {
        config_file::resolve_config_source(config, &config_file::current_env().as_path_env())
    }
}

pub(crate) use crate::clock::unix_secs as now_unix;

/// Where the config file came from — for the error text: a path or "the settings file (not used)".
fn file_hint(r: &config_file::FileReport) -> String {
    match &r.path {
        Some(p) => p.display().to_string(),
        None => "the settings file (not used)".to_string(),
    }
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
