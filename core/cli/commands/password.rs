//! The `password reset` subcommand: resets the node page password. If the node is running, it asks the node through
//! `POST /api/auth/reset` and prints the addresses with a temporary token; if not, it deletes the password file itself.
//! Tokens and addresses with a token go only through `println!`, not `output::say` (which writes to the `/api/log` log).
//! Standard output holds the addresses only; the notes go to standard error.

use serde_json::Value;

use super::client::{LinkError, Target};
use crate::cli::args::Globals;
use crate::node::output::NET_NAME;
use crate::web_gui::auth::tickets::temp_ttl_text;

/// Entry point from `main`: finds the node and resets the password.
pub(crate) async fn run_password_command(g: &Globals) -> anyhow::Result<()> {
    g.allow("password", &[])?;
    let target = Target::resolve(g.config.clone(), g.web_port).map_err(anyhow::Error::msg)?;
    reset(&target).map_err(anyhow::Error::msg)
}

/// Resets the password on a live node or on disk.
fn reset(t: &Target) -> Result<(), String> {
    match t.call("POST", "/api/auth/reset", Some("{}")) {
        Ok((200, body)) => {
            print_urls(&body);
            Ok(())
        }
        Ok((code, body)) => Err(refusal(t, code, &body)),
        Err(LinkError::NotRunning) => remove_offline(t),
        Err(other) => Err(format!("{:#}", t.link_error(other))),
    }
}

fn print_urls(body: &str) {
    let json: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    for url in json["urls"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        println!("{url}");
    }
    eprintln!(
        "{NET_NAME} reset the password. The link is valid for {} and works once.",
        temp_ttl_text()
    );
}

fn refusal(t: &Target, code: u16, body: &str) -> String {
    if t.token().is_empty() {
        return format!("{NET_NAME} refused the request (code {code}). There is no web-token file next to the settings file {}. A password reset needs the permanent token from that file.", t.path.display());
    }
    let head: String = body.chars().take(200).collect();
    format!("{NET_NAME} refused the password reset (code {code}): {head}")
}

fn remove_offline(t: &Target) -> Result<(), String> {
    let existed = crate::web_gui::take_password_file(&t.dir)
        .map_err(|e| format!("{NET_NAME} could not remove the password file: {e}"))?;
    if !existed {
        return Err(format!(
            "There is no page password file in {}, so there is nothing to reset. If {NET_NAME} keeps its settings in another folder, use --config <PATH>.",
            t.dir.display()
        ));
    }
    eprintln!("{NET_NAME} reset the password. {NET_NAME} is not running. When it starts, it prints a one-time sign-in link.");
    eprintln!(
        "If {NET_NAME} uses a different page port, run the command again with --web-port <PORT>."
    );
    Ok(())
}

#[cfg(test)]
#[path = "password_tests.rs"]
mod tests;
