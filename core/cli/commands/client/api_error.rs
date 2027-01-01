//! A refusal from the node: the HTTP status, the error code and the message of the reply, and what to do next.

use std::fmt;

use serde_json::Value;

use crate::cli::program_name::program_name;
use crate::node::output::NET_NAME;

/// A reply with a status other than 2xx. It sits in the chain of the returned error (exit code 1).
#[derive(Debug)]
pub(crate) struct ApiError {
    pub status: u16,
    pub code: String,
    pub message: String,
    pub body: Value,
    /// Whether the settings file was named explicitly; a refused sign-in then points at that file.
    config_given: bool,
}

impl ApiError {
    /// Reads `error` and `message` from the body of the reply; a body that isn't JSON leaves both empty.
    pub(crate) fn from_reply(status: u16, body: &str) -> ApiError {
        let body: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        let text = |key: &str| body[key].as_str().unwrap_or("").to_string();
        ApiError {
            status,
            code: text("error"),
            message: text("message"),
            body,
            config_given: false,
        }
    }

    /// Tells the advice for a refused sign-in whether `--config` was already passed.
    pub(crate) fn with_config_given(mut self, given: bool) -> ApiError {
        self.config_given = given;
        self
    }

    /// What to do next, from the code of the reply or, for a refused sign-in, from the status.
    fn advice(&self) -> Option<String> {
        match (refusal_advice(&self.code), self.status) {
            (Some(advice), _) => Some(advice),
            (None, 401) => Some(sign_in_advice(self.config_given)),
            _ => None,
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self.message.is_empty() {
            true => format!("{NET_NAME} answered HTTP {}", self.status),
            false => self.message.clone(),
        };
        write!(f, "{}.", text.trim_end_matches('.'))?;
        match self.advice() {
            Some(advice) => write!(f, " {advice}"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for ApiError {}

/// What to do when the node and the command do not use the same page token.
fn sign_in_advice(config_given: bool) -> String {
    match config_given {
        true => format!("Check that --config points at the settings of the running {NET_NAME}."),
        false => {
            format!("Run the command as the user that runs {NET_NAME}, or use --config.")
        }
    }
}

/// The error for a program on the page port that did not prove that it knows the token.
pub(crate) fn not_proven(port: u16, config_given: bool) -> anyhow::Error {
    anyhow::anyhow!(
        "The program on port {port} did not prove that it is the {NET_NAME} node with these settings. No token was sent. {} If you updated {NET_NAME}, restart it.",
        sign_in_advice(config_given)
    )
}

/// What to do after a refusal, by the code of the reply; `None` for a code that needs no advice.
pub(crate) fn refusal_advice(code: &str) -> Option<String> {
    let prog = program_name();
    let text = match code {
        "not_admin" => "Ask an admin of this town.".to_string(),
        "self_target" | "creator" => {
            format!("Choose another member from the list in `{prog} member list`.")
        }
        "not_member" | "left" => format!("Run `{prog} member list` to see who is in the town."),
        "not_pending" => {
            format!("Waiting members have the status `pending` in `{prog} member list`.")
        }
        "last_admin" => {
            format!("First, make another member an admin: `{prog} member admin <member>`.")
        }
        "no_effect" => "Check the clock of this computer, then try again.".to_string(),
        "member_offline" => "Turn on Mesh Town on that device, then try again.".to_string(),
        "denied_by_me" => format!("Run `{prog} member list` to see the status of the member."),
        "denied_by_member" => {
            format!("Run `{prog} member list` to see if this computer is still in the town.")
        }
        "log_closed" => "On that device, open About and turn on \"Let members read this log\". Then choose your computer.".to_string(),
        "log_busy" => "Try again in a minute.".to_string(),
        "log_unsupported" => "Update Mesh Town on that device.".to_string(),
        "network_deleted" | "unknown_net" => format!("See `{prog} town list`."),
        "network_present" => {
            format!("Choose another town with --town, or run `{prog} town list` to see your towns.")
        }
        "net_already_added" => {
            format!("This town is already on this computer: `{prog} town list`.")
        }
        "too_many_nets" => format!("First, leave a town: `{prog} leave --town <town> --yes`."),
        "no_town" => format!(
            "To create a town, run: `{prog} town create <name>`. To join a town, run: `{prog} join \"<invite>\"`."
        ),
        "busy" => "Try again in a moment.".to_string(),
        "stopping" => {
            format!("{NET_NAME} is stopping. Wait until it has stopped, then start it again.")
        }
        _ => return None,
    };
    Some(text)
}

#[cfg(test)]
#[path = "api_error_tests.rs"]
mod tests;
