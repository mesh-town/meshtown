//! Joining by invite in the `run` command: decides whether to spend the invite, waits for the town key from
//! members and writes the received key to the settings file.
//! What it does not do: start the node or parse the invite string (that is `crate::invite`).

use portable_atomic::AtomicU64;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use crate::config::config_file::{
    self, new_secret, LoadedConfigFile, RunConfig, SaveError, Settings,
};
use crate::invite::redeem::{redeem, Progress, RedeemError, RedeemOpts};
use crate::invite::rekey::redeem_or_rekey;
use crate::invite::{check_fresh, same_network, ParsedInvite};
use crate::members::network_key::NetworkKey;
use crate::node::host::MAX_NETS;
use crate::node::output::say;
use crate::transport::net::{MemNet, NodeSecret};

use super::invite_addnet::{
    net_limit_reached, prepare_new_slot, save_prepared_slot, saved_slot_keys,
};

/// What to do with the invite in this run.
pub(crate) enum InviteStep {
    /// There is no invite.
    None,
    /// The key of this network is already there (`--key`, the settings file or a network slot): the invite is not spent.
    KeepKey,
    /// There is no key: get it from the members by the invite and save it in the settings file.
    Redeem(ParsedInvite),
    /// The node has the key of another network: get the key by the invite and keep it as a separate network.
    AddNet(ParsedInvite),
}

/// What this run did with the invite before the node started.
#[derive(Clone, Debug)]
pub(crate) enum InviteUse {
    /// The invite was spent to get the town key.
    Redeemed(ParsedInvite),
    /// The key was already there: the invite is kept for later.
    Kept(ParsedInvite),
}

impl InviteUse {
    /// The invite the node should watch its own admission with, spending it if the members turn it away;
    /// `None` when the invite is already spent.
    pub(crate) fn to_watch(&self) -> Option<ParsedInvite> {
        match self {
            InviteUse::Kept(p) => Some(p.clone()),
            InviteUse::Redeemed(_) => None,
        }
    }

    /// The invite itself, whatever was done with it.
    pub(crate) fn into_parsed(self) -> ParsedInvite {
        match self {
            InviteUse::Redeemed(p) | InviteUse::Kept(p) => p,
        }
    }
}

const TEXT_WAITING: &str =
    "This computer is waiting for the members listed in the invite. When one of them is online, this computer joins the town.";

/// Decides the fate of the invite before any trip to the network. A refusal does not spend the invite.
pub(crate) fn plan_invite(
    inv: Option<ParsedInvite>,
    cli_key: Option<&str>,
    file_key: Option<&str>,
    slot_keys: &[Option<String>],
    now: u64,
) -> anyhow::Result<InviteStep> {
    let Some(inv) = inv else {
        return Ok(InviteStep::None);
    };
    if let Some(key) = cli_key {
        require_cli_key_matches_invite(&inv, key)?;
        return Ok(InviteStep::KeepKey);
    }
    let Some(file_key) = file_key else {
        check_fresh(&inv.head, now)?;
        return Ok(InviteStep::Redeem(inv));
    };
    if same_network(&inv.head, file_key).unwrap_or(false) || known_in_slots(&inv, slot_keys) {
        return Ok(InviteStep::KeepKey);
    }
    if net_limit_reached(slot_keys) {
        anyhow::bail!(
            "This computer can be in up to {MAX_NETS} towns. Mesh Town did not use the invite."
        );
    }
    check_fresh(&inv.head, now)?;
    Ok(InviteStep::AddNet(inv))
}

fn known_in_slots(inv: &ParsedInvite, slot_keys: &[Option<String>]) -> bool {
    slot_keys
        .iter()
        .flatten()
        .any(|k| same_network(&inv.head, k).unwrap_or(false))
}

fn require_cli_key_matches_invite(inv: &ParsedInvite, key: &str) -> anyhow::Result<bool> {
    if same_network(&inv.head, key)? {
        return Ok(true);
    }
    anyhow::bail!(
        "The key from --key (or MESHTOWN_KEY) and the invite are for different towns. Mesh Town did not use the invite."
    )
}

/// Everything about the invite in `run`: the decision, joining or the "key already known" mark, the log notes.
/// Returns what was done with the parsed string (the label and the members' addresses for the first join are taken
/// from it); `None` when there is no invite or it went to another network slot, which the main network has no use for.
pub(crate) async fn settle_invite(
    inv: Option<ParsedInvite>,
    cli_key: Option<&str>,
    run: &mut RunConfig,
    typed_domains: &[String],
    now: u64,
) -> anyhow::Result<Option<InviteUse>> {
    let file_key = run.file_settings.net.network_key.clone();
    let slot_keys = run
        .file_report
        .path
        .as_deref()
        .map(saved_slot_keys)
        .unwrap_or_default();
    let step = plan_invite(inv.clone(), cli_key, file_key.as_deref(), &slot_keys, now)?;
    for note in inv.iter().flat_map(|p| p.warnings.iter()) {
        say("invite", note);
    }
    match step {
        InviteStep::None => Ok(None),
        InviteStep::KeepKey => {
            say(
                "invite",
                "This computer already has the key of this town. Mesh Town uses the invite only if the members refuse this computer.",
            );
            Ok(inv.map(InviteUse::Kept))
        }
        InviteStep::Redeem(p) => {
            redeem_for_run(&p, run, now).await?;
            Ok(Some(InviteUse::Redeemed(p)))
        }
        InviteStep::AddNet(p) => {
            add_redeemed_net(&p, run, typed_domains, now).await?;
            Ok(None)
        }
    }
}

/// Joins by the invite and keeps the network as a slot; a failed save is a warning, the run goes on without it.
async fn add_redeemed_net(
    p: &ParsedInvite,
    run: &RunConfig,
    typed_domains: &[String],
    now: u64,
) -> anyhow::Result<()> {
    let mut slot = prepare_new_slot(run, now)?;
    let (text, new_owner) = redeem_text(p, &slot.run.secret, None).await?;
    if let Some(new) = new_owner {
        slot.run.secret = new;
    }
    say(
        "invite",
        "Mesh Town received the town key and is adding the town.",
    );
    if let Err(why) = save_prepared_slot(run, slot, &text, typed_domains, &p.peers, now) {
        say(
            "invite",
            format!("Mesh Town could not save the town key: {why:#}. It needs a new invite the next time it starts."),
        );
    }
    Ok(())
}

/// Waits for the key from the members, puts it into the run settings and into the settings file.
pub(crate) async fn redeem_for_run(
    p: &ParsedInvite,
    run: &mut RunConfig,
    now: u64,
) -> anyhow::Result<()> {
    redeem_for_run_on(p, run, now, None).await
}

/// `redeem_for_run` over the given in-memory network (tests) or the real one.
async fn redeem_for_run_on(
    p: &ParsedInvite,
    run: &mut RunConfig,
    now: u64,
    net: Option<&Arc<MemNet>>,
) -> anyhow::Result<()> {
    let (text, new_owner) = redeem_text(p, &run.secret, net).await?;
    if let Some(new) = new_owner {
        run.secret = new;
    }
    run.effective_settings = with_key(std::mem::take(&mut run.effective_settings), &text);
    say(
        "invite",
        "Mesh Town received the town key and is joining the town.",
    );
    persist_key(run, &text, now)
}

/// Waits for the key from the members, redeeming the invite with `secret`, and returns it as the text a settings
/// file holds. When the network refused `secret` as excluded, the invite is redeemed again with a fresh key,
/// which is returned as well.
async fn redeem_text(
    p: &ParsedInvite,
    secret: &NodeSecret,
    net: Option<&Arc<MemNet>>,
) -> anyhow::Result<(String, Option<NodeSecret>)> {
    say("invite", TEXT_WAITING);
    let opts = RedeemOpts::for_head(&p.head);
    let last = AtomicU64::new(0);
    let note = |pr: Progress| report_progress(&last, pr);
    let fresh = || new_secret().map_err(|e| RedeemError::Bind(format!("{e:#}")));
    let attempt = |owner: NodeSecret| attempt(p, &opts, &note, net, owner);
    let done = redeem_or_rekey(secret, fresh, attempt).await?;
    if done.new_owner.is_some() {
        say("invite", REKEY_NOTE);
    }
    Ok((p.head.key_text(&done.key), done.new_owner))
}

/// One redeem attempt with `owner` on its own ephemeral transport.
async fn attempt(
    p: &ParsedInvite,
    opts: &RedeemOpts,
    note: &(dyn Fn(Progress) + Send + Sync),
    net: Option<&Arc<MemNet>>,
    owner: NodeSecret,
) -> Result<NetworkKey, RedeemError> {
    let transport = crate::node::bind_ephemeral(net)
        .await
        .map_err(|e| RedeemError::Bind(format!("{e:#}")))?;
    redeem(&p.head, &p.peers, opts, note, transport, &owner).await
}

const REKEY_NOTE: &str = "An admin removed this computer from the town, so the town refused its old key. This computer joined again with a new key.";

/// A progress line: only when the pause between rounds has changed.
fn report_progress(last: &AtomicU64, pr: Progress) {
    let Progress::Waiting(pause) = pr else {
        return;
    };
    if last.swap(pause.as_secs(), Ordering::Relaxed) == pause.as_secs() {
        return;
    }
    say(
        "invite",
        format!(
            "No member has answered yet. Mesh Town tries again in {} seconds.",
            pause.as_secs()
        ),
    );
}

const TEXT_NO_FILE: &str =
    "Mesh Town did not save the town key because it runs without a settings file. \
It needs a new invite the next time it starts.";

/// Writes the received key into the settings file itself (only `network.key` changes, the run flags
/// do not get into the file) and updates `run.file_settings` and the revision. A failure is a warning, the run goes on.
pub(crate) fn persist_key(run: &mut RunConfig, key_text: &str, now: u64) -> anyhow::Result<()> {
    let Some(path) = run.file_report.path.clone() else {
        say("invite", TEXT_NO_FILE);
        return Ok(());
    };
    match write_key(run, &path, key_text, now) {
        Ok((rev, settings)) => {
            run.file_settings = settings;
            run.file_report.rev = rev;
        }
        Err(why) => say(
            "invite",
            format!(
                "Mesh Town could not save the town key to the settings file {}: {why}. \
                It needs a new invite the next time it starts.",
                path.display()
            ),
        ),
    }
    Ok(())
}

fn write_key(
    run: &RunConfig,
    path: &Path,
    key_text: &str,
    now: u64,
) -> Result<(u64, Settings), String> {
    if run.file_report.overwrite_refused {
        return Err(
            "Mesh Town did not change the file, because a change could lose data".to_string(),
        );
    }
    let saved = match config_file::load_config_file(path) {
        LoadedConfigFile::Parsed(p) => {
            let s = with_key(p.settings, key_text);
            config_file::save_config_file(path, Some(p.rev), now, &run.secret, &s).map(|r| (r, s))
        }
        LoadedConfigFile::Absent => {
            let s = with_key(run.file_settings.clone(), key_text);
            let floor = run.file_report.rev;
            config_file::save_with_floor(path, None, floor, now, &run.secret, &s).map(|r| (r, s))
        }
        LoadedConfigFile::Unreadable(m) | LoadedConfigFile::Invalid(m) => {
            return Err(format!("Mesh Town cannot read the file: {m}"))
        }
    };
    saved.map_err(save_text)
}

fn with_key(mut settings: Settings, key_text: &str) -> Settings {
    if settings.net.network_key.as_deref() != Some(key_text) {
        settings.net.log_readers = None;
    }
    settings.net.network_key = Some(key_text.to_string());
    settings
}

pub(super) fn save_text(e: SaveError) -> String {
    match e {
        SaveError::StaleRev(_) => "file changed during the write".to_string(),
        SaveError::Io(t) => t,
    }
}

#[cfg(test)]
#[path = "invite_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "invite_log_tests.rs"]
mod log_tests;
