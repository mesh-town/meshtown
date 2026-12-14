//! `config set <path> <value>`: one setting, written through the running node or, when none runs, into the file.

use serde_json::{json, Value};

use super::assign::value_of;
use super::file::{place, save, saved_note};
use crate::cli::args::{Global, Globals};
use crate::cli::commands::access::settings_io::Route;
use crate::cli::commands::client::{print_json, Node};
use crate::cli::exit::UsageError;
use crate::cli::program_name::program_name;
use crate::config::config_file::{load_config_file, FieldSet, LoadedConfigFile, SetRefusal};
use crate::node::output::NET_NAME;

pub(super) fn run(path: &str, value: &str, g: &Globals) -> anyhow::Result<()> {
    g.allow("config set", &[Global::Net, Global::Json])?;
    let set = FieldSet::check(path, value_of(value)).map_err(refusal)?;
    write_checked(
        &set,
        crate::cli::commands::vpn::check_session,
        || place(g),
        g.json,
    )
}

/// The body of `run`: the check of the session comes first, so a refusal writes nothing and reaches no node.
pub(super) fn write_checked(
    set: &FieldSet,
    check: impl FnOnce() -> anyhow::Result<()>,
    route: impl FnOnce() -> anyhow::Result<Route>,
    json: bool,
) -> anyhow::Result<()> {
    gate(set, check)?;
    write_field(route()?, set, json)
}

/// Switching the VPN on is checked against the session first (on Linux, an SSH session can be cut off); any other
/// change passes.
pub(super) fn gate(
    set: &FieldSet,
    check: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    match (set.path(), set.value()) {
        ("tunnel.enabled", Value::Bool(true)) => check(),
        _ => Ok(()),
    }
}

/// Writes one checked field: through the running node, or into the settings file with the note for the service.
pub(crate) fn write_field(route: Route, set: &FieldSet, json: bool) -> anyhow::Result<()> {
    match route {
        Route::Live(node) => live(&node, set, json),
        Route::File(file) => {
            save(&file, set)?;
            eprintln!("{}", saved_note(set, &file));
            if let Some(note) = hold_note(set, &file, tell_service) {
                eprintln!("{note}");
            }
            Ok(())
        }
    }
}

/// The settings the tunnel service keeps its protection by.
const HOLD_PATHS: [&str; 3] = ["tunnel.apps", "tunnel.apps_mode", "socks.strict"];

/// What is said when the service did not take the new settings.
const HOLD_NOT_TAKEN: &str =
    "The VPN service did not receive the change. The change applies when Mesh Town starts again.";

/// After a save into the file: when `set` changed what the service protects by, `send` hands it the list and the
/// strictness the file now holds (it answers whether the service took them); the note is the line to print.
pub(super) fn hold_note(
    set: &FieldSet,
    file: &std::path::Path,
    send: impl FnOnce(&[String], bool) -> bool,
) -> Option<&'static str> {
    if !HOLD_PATHS.contains(&set.path()) {
        return None;
    }
    let LoadedConfigFile::Parsed(p) = load_config_file(file) else {
        return None;
    };
    let process = &p.settings.process;
    let taken = send(&process.helper_apps(), process.socks_strict);
    (!taken).then_some(HOLD_NOT_TAKEN)
}

/// Asks the tunnel service for the `hold` (a separate thread and runtime: the command runs inside one). Where
/// there is no service there is nothing to tell, so nothing is noted.
#[cfg(all(
    feature = "tunnel",
    any(windows, target_os = "macos", target_os = "linux")
))]
fn tell_service(apps: &[String], hold: bool) -> bool {
    use crate::tunnel::{client::Cmd, elevate::service_ask};
    let cmd = Cmd::hold(apps, hold);
    let sent = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?;
                rt.block_on(service_ask(cmd))
            })
            .join()
    });
    matches!(sent, Ok(Ok(_)))
}

#[cfg(not(all(
    feature = "tunnel",
    any(windows, target_os = "macos", target_os = "linux")
)))]
fn tell_service(_apps: &[String], _hold: bool) -> bool {
    true
}

pub(crate) fn refusal(r: SetRefusal) -> anyhow::Error {
    let prog = program_name();
    match r {
        SetRefusal::Unknown(path) => anyhow::Error::new(UsageError(format!(
            "There is no setting `{path}`. To see all settings, run `{prog} config get`."
        ))),
        SetRefusal::ReadOnly("web.port") => {
            anyhow::anyhow!("You cannot change the page port with this command. To change it, edit web.port in the settings file, then restart Mesh Town. For one run, use --web-port.")
        }
        SetRefusal::ReadOnly(path) => anyhow::anyhow!("You cannot change `{path}`."),
        SetRefusal::NetworkKey => {
            anyhow::anyhow!(
                "You cannot set the town key with this command. Use `{prog} join <key>`."
            )
        }
        SetRefusal::BadValue { path, expected } => {
            anyhow::anyhow!("`{path}` expects {expected}")
        }
    }
}

/// The patch the node merges: only this field, in its section.
pub(super) fn patch(set: &FieldSet) -> Value {
    let (section, key) = set.path().split_once('.').unwrap_or((set.path(), ""));
    json!({ section: { key: set.value() } })
}

/// Whether the node can take this field now; the text is the refusal.
pub(super) fn live_refusal(set: &FieldSet, current: &Value) -> Option<String> {
    let listed = current["read_only"]
        .as_array()
        .is_some_and(|l| l.iter().any(|p| p.as_str() == Some(set.path())));
    match (set.is_file_only(), listed) {
        (true, _) => Some(format!(
            "`{}` exists only in the settings file. Stop {NET_NAME}, then run this command again.",
            set.path()
        )),
        (_, true) => Some(format!(
            "`{}` applies to all towns. Run the command without --town.",
            set.path()
        )),
        _ => None,
    }
}

fn live(node: &Node, set: &FieldSet, json: bool) -> anyhow::Result<()> {
    let current = node.call("GET", &node.net_path("config"), None)?;
    let check = crate::cli::commands::vpn::check_session;
    let reply = live_put(set, &current, check, |patch| node.put_config(patch))?;
    eprintln!("Mesh Town saved {}.", set.path());
    report(&reply, set.path());
    if json {
        print_json(&reply);
    }
    Ok(())
}

/// The body of `live` up to the write: a refusal of the node or of the session check stops before `put` runs.
pub(super) fn live_put(
    set: &FieldSet,
    current: &Value,
    check: impl FnOnce() -> anyhow::Result<()>,
    put: impl FnOnce(&Value) -> anyhow::Result<Value>,
) -> anyhow::Result<Value> {
    if let Some(why) = live_refusal(set, current) {
        anyhow::bail!(why)
    }
    if starts_vpn(current, set) {
        check()?;
    }
    put(&patch(set))
}

/// Whether this edit of the app list or mode makes the node switch the VPN on by itself: the wish was off (the
/// setting is on, but the mode is `selected` with an empty list) and is on after the edit. `tunnel.enabled` is
/// not checked here: `gate` does it. `current` is the `config` document of the node, which holds the file values:
/// when `run --set` gave a VPN setting, the real wish is not in it, so the edit counts as one that starts the VPN.
pub(super) fn starts_vpn(current: &Value, set: &FieldSet) -> bool {
    if !matches!(set.path(), "tunnel.apps" | "tunnel.apps_mode") {
        return false;
    }
    if vpn_set_by_flag(current) {
        return true;
    }
    let tunnel = &current["config"]["tunnel"];
    let enabled = tunnel["enabled"].as_bool().unwrap_or(false);
    let mut mode = tunnel["apps_mode"].as_str().unwrap_or("all").to_string();
    let mut empty = tunnel["apps"].as_array().is_none_or(|l| l.is_empty());
    let wish = |mode: &str, empty: bool| enabled && !(mode == "selected" && empty);
    let before = wish(&mode, empty);
    match (set.path(), set.value()) {
        ("tunnel.apps", Value::Array(list)) => empty = list.is_empty(),
        (_, Value::String(m)) => mode = m.clone(),
        _ => {}
    }
    !before && wish(&mode, empty)
}

/// Whether this run of the node holds a VPN setting given on its command line.
fn vpn_set_by_flag(current: &Value) -> bool {
    let given = current["cli_overrides"].as_array();
    given.is_some_and(|l| {
        l.iter()
            .filter_map(Value::as_str)
            .any(|p| p.starts_with("tunnel."))
    })
}

/// The stderr notes after a save: what only takes effect later, and what this run overrides.
pub(super) fn restart_notes(reply: &Value, path: &str) -> Vec<String> {
    let listed = |key: &str| {
        reply[key]
            .as_array()
            .is_some_and(|l| l.iter().any(|p| p.as_str() == Some(path)))
    };
    let mut notes = Vec::new();
    if listed("restart_pending") {
        notes.push(format!("The setting applies after {NET_NAME} restarts."));
    }
    if listed("cli_overrides") {
        notes
            .push("Mesh Town keeps using the value that you gave when you started it.".to_string());
    }
    notes
}

fn report(reply: &Value, path: &str) {
    for note in restart_notes(reply, path) {
        eprintln!("{note}");
    }
}

#[cfg(test)]
#[path = "set_tests.rs"]
mod tests;
