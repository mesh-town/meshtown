//! The node's side of the control channel: reads the helper's nonce, sends a signed request, accepts only an answer
//! signed for that request. The token itself is never sent.

use std::net::Ipv4Addr;
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use super::control::{is_nonce, mac_matches, new_nonce, reply_mac, request_mac};

/// How long a whole request may take.
#[cfg_attr(
    any(windows, target_os = "macos", target_os = "linux"),
    allow(dead_code)
)]
const ASK_TIMEOUT: Duration = Duration::from_secs(2);

/// A command of the channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Cmd {
    Status,
    Stop,
    Reload,
    /// Built only by the `tunnel-service release` command (Windows, macOS).
    #[cfg_attr(
        not(any(windows, target_os = "macos", target_os = "linux")),
        allow(dead_code)
    )]
    Release,
    /// The new list and strictness for the saved protection (the service only; the body is the JSON of `hold`).
    #[cfg_attr(
        not(any(windows, target_os = "macos", target_os = "linux")),
        allow(dead_code)
    )]
    Hold(String),
}

impl Cmd {
    /// The `hold` command with `apps` and the strictness.
    #[cfg_attr(
        not(any(windows, target_os = "macos", target_os = "linux")),
        allow(dead_code)
    )]
    pub(crate) fn hold(apps: &[String], hold: bool) -> Self {
        Cmd::Hold(serde_json::json!({ "apps": apps, "hold": hold }).to_string())
    }

    /// The request line.
    pub(crate) fn word(&self) -> std::borrow::Cow<'static, str> {
        match self {
            Cmd::Status => "status".into(),
            Cmd::Stop => "stop".into(),
            Cmd::Reload => "reload".into(),
            Cmd::Release => "release".into(),
            Cmd::Hold(body) => format!("hold {body}").into(),
        }
    }
}

/// What the helper answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Reply {
    pub(crate) state: String,
    /// The physical interface the helper sees.
    pub(crate) iface: String,
    /// Why a start failed (the service says it with `failed`); empty when there is nothing to say.
    pub(crate) reason: String,
    /// The version of the service protocol (`status` of the service says it; no field, 0).
    pub(crate) proto: u32,
}

/// Sends `cmd` to the helper on 127.0.0.1 and reads its answer; an answer not signed with the token is an error.
#[cfg_attr(
    any(windows, target_os = "macos", target_os = "linux"),
    allow(dead_code)
)]
pub(crate) async fn ask(control_port: u16, token: &str, cmd: Cmd) -> Result<Reply> {
    let word = cmd.word();
    let exchange = exchange(control_port, token, &word);
    let line = tokio::time::timeout(ASK_TIMEOUT, exchange)
        .await
        .context("the helper did not answer in time")??;
    parse_reply(&line)
}

#[cfg_attr(
    any(windows, target_os = "macos", target_os = "linux"),
    allow(dead_code)
)]
async fn exchange(port: u16, token: &str, cmd: &str) -> Result<String> {
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
    let (read, mut write) = stream.into_split();
    let mut reader = BufReader::new(read);
    let mut nonce_h = String::new();
    reader.read_line(&mut nonce_h).await?;
    let nonce_h = nonce_h.trim();
    anyhow::ensure!(is_nonce(nonce_h), "the helper sent no proper nonce");
    let nonce_c = new_nonce()?;
    let mac = request_mac(token, nonce_h, &nonce_c, cmd);
    write
        .write_all(format!("{mac} {nonce_c} {cmd}\n").as_bytes())
        .await?;
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    signed_json(token, &nonce_c, cmd, &line)
}

/// The JSON of an answer line `<json> <mac>`, if the signature is the helper's for this very request.
#[cfg_attr(
    any(windows, target_os = "macos", target_os = "linux"),
    allow(dead_code)
)]
fn signed_json(token: &str, nonce_c: &str, cmd: &str, line: &str) -> Result<String> {
    let (json, mac) = line
        .trim_end()
        .rsplit_once(' ')
        .context("no signed answer")?;
    let right = reply_mac(token, nonce_c, cmd, json);
    anyhow::ensure!(
        mac_matches(mac, right),
        "the answer is not signed by the helper"
    );
    Ok(json.to_string())
}

pub(crate) fn parse_reply(line: &str) -> Result<Reply> {
    let value: serde_json::Value = serde_json::from_str(line).context("bad answer")?;
    if let Some(why) = value.get("error") {
        anyhow::bail!("the helper refused: {why}");
    }
    let text = |key: &str| value.get(key).and_then(|v| v.as_str()).map(str::to_string);
    let state = text("state").context("no state in the answer")?;
    Ok(Reply {
        state,
        iface: text("iface").unwrap_or_default(),
        reason: text("reason").unwrap_or_default(),
        proto: value
            .get("proto")
            .and_then(|p| p.as_u64())
            .and_then(|p| u32::try_from(p).ok())
            .unwrap_or(0),
    })
}
