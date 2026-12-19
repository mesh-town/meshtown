//! `town create`: makes a network on the running node, or with `--key-only` only prints a new key.

use serde_json::{json, Value};

use super::key_form::raw_form;
use super::key_only::key_only;
use crate::cli::args::{Global, Globals};
use crate::cli::commands::client::{print_json, ApiError, Node};
use crate::cli::exit::UsageError;
use crate::cli::program_name::program_name;
use crate::members::network_key::normalize_label;

/// A request function: method, path and body; the reply body or an error.
type Call<'a> = dyn FnMut(&str, &str, Option<&Value>) -> anyhow::Result<Value> + 'a;

/// A network the node made.
#[derive(Debug)]
struct Created {
    /// The reply of the last `network/create` request.
    body: Value,
    key: String,
    /// The slot added because the chosen one already had a network.
    new_slot: Option<String>,
}

/// Which forms of the key the person asked to see.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Flags {
    pub(super) show_key: bool,
    pub(super) raw: bool,
}

pub(super) fn run(
    label: &[String],
    flags: Flags,
    key_only_mode: bool,
    g: &Globals,
) -> anyhow::Result<()> {
    let raw = flags.raw;
    match key_only_mode {
        true => {
            g.allow("town create", &[])?;
            key_only(label, raw, g.config.as_deref())
        }
        false => {
            g.allow("town create", &[Global::Net, Global::Json])?;
            on_node(label, flags, g)
        }
    }
}

fn on_node(label: &[String], flags: Flags, g: &Globals) -> anyhow::Result<()> {
    let label = checked_label(label)?;
    refuse_raw_json(flags.raw, g)?;
    let node = Node::connect(g)?;
    let mut call = |method: &str, path: &str, body: Option<&Value>| node.call(method, path, body);
    let created = create_in(&mut call, &node.base, node.explicit_net, &label)?;
    print_created(&created, &label, flags, g)
}

/// The label as the node will take it; none, or one the node would refuse, is a usage error.
fn checked_label(words: &[String]) -> anyhow::Result<String> {
    let prog = program_name();
    if words.is_empty() {
        return Err(usage(format!(
            "A town needs a name. Run `{prog} town create <name>`. To print only a key, add --key-only."
        )));
    }
    normalize_label(&words.join(" ")).map_err(|e| usage(format!("{e}")))
}

fn refuse_raw_json(raw: bool, g: &Globals) -> anyhow::Result<()> {
    match raw && g.json {
        true => Err(usage(format!(
            "--json prints the reply without changes. You cannot use --raw with --json. For help, run: {} town create --help",
            program_name()
        ))),
        false => Ok(()),
    }
}

fn usage(text: String) -> anyhow::Error {
    anyhow::Error::new(UsageError(text))
}

/// Creates the network in the chosen slot. A slot that has a network is not touched: without `--town` a new slot
/// is added and the network goes there.
fn create_in(
    call: &mut Call<'_>,
    base: &str,
    explicit_net: bool,
    label: &str,
) -> anyhow::Result<Created> {
    match post_create(call, base, label) {
        Ok(body) => created(body, None),
        Err(e) if !is_present(&e) => Err(e),
        Err(_) if explicit_net => {
            anyhow::bail!("That town already exists. To create a new town, do not use --town.")
        }
        Err(_) => in_new_slot(call, label),
    }
}

fn in_new_slot(call: &mut Call<'_>, label: &str) -> anyhow::Result<Created> {
    let added = call("POST", "/api/nets", None)?;
    let slot = added["slot"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("Mesh Town added a town but did not give its number."))?
        .to_string();
    let body = post_create(call, &format!("/api/net/{slot}"), label)?;
    created(body, Some(slot))
}

fn post_create(call: &mut Call<'_>, base: &str, label: &str) -> anyhow::Result<Value> {
    call(
        "POST",
        &format!("{base}/network/create"),
        Some(&json!({"label": label})),
    )
}

fn created(body: Value, new_slot: Option<String>) -> anyhow::Result<Created> {
    let key = body["key"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("the node's answer has no key"))?
        .to_string();
    Ok(Created {
        body,
        key,
        new_slot,
    })
}

fn is_present(e: &anyhow::Error) -> bool {
    let refused = e.chain().find_map(|c| c.downcast_ref::<ApiError>());
    refused.is_some_and(|a| a.code == "network_present")
}

/// What the command prints: the stdout text, if any, and the stderr lines.
type Lines = (Option<String>, Vec<String>);

const KEY_WARNING: &str = "This is the town key. Keep it secret. Any computer with this key can join the town. To add a person, use an invite.";

fn print_created(c: &Created, label: &str, flags: Flags, g: &Globals) -> anyhow::Result<()> {
    let flags = match g.json {
        true => Flags::default(),
        false => flags,
    };
    if g.json {
        print_json(&c.body);
    }
    let (out, err) = created_lines(c, label, flags)?;
    if let Some(text) = out {
        println!("{text}");
    }
    err.iter().for_each(|line| eprintln!("{line}"));
    Ok(())
}

/// The key goes to stdout only with `--show-key` or `--raw`, after a warning on stderr.
fn created_lines(c: &Created, label: &str, flags: Flags) -> anyhow::Result<Lines> {
    let key = match (flags.show_key, flags.raw) {
        (_, true) => Some(raw_form(&c.key)?),
        (true, false) => Some(c.key.clone()),
        (false, false) => None,
    };
    let mut err = Vec::new();
    if key.is_some() {
        err.push(KEY_WARNING.to_string());
    }
    let shown = c.body["label"].as_str().unwrap_or(label);
    err.push(format!(
        "Mesh Town created the town \"{shown}\". This computer is its admin."
    ));
    err.push(invite_hint(c.new_slot.as_deref()));
    if let Some(slot) = &c.new_slot {
        err.push(format!("The new town has the number {slot}."));
    }
    Ok((key, err))
}

fn invite_hint(new_slot: Option<&str>) -> String {
    let prog = program_name();
    match new_slot {
        Some(slot) => format!("To invite a person, run: {prog} invite --town {slot}"),
        None => format!("To invite a person, run: {prog} invite"),
    }
}

#[cfg(test)]
#[path = "create_tests.rs"]
mod tests;
