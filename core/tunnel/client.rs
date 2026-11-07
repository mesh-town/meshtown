//! The node's side of the control channel: one request line, one JSON line in answer.

use std::net::Ipv4Addr;
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

/// How long a whole request may take.
const ASK_TIMEOUT: Duration = Duration::from_secs(2);

/// A command of the channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cmd {
    Status,
    Stop,
    Reload,
}

impl Cmd {
    fn word(self) -> &'static str {
        match self {
            Cmd::Status => "status",
            Cmd::Stop => "stop",
            Cmd::Reload => "reload",
        }
    }
}

/// What the helper answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Reply {
    pub(crate) state: String,
    /// The physical interface the helper sees.
    pub(crate) iface: String,
}

/// Sends `cmd` to the helper on 127.0.0.1 and reads its answer; a refusal (wrong token) is an error.
pub(crate) async fn ask(control_port: u16, token: &str, cmd: Cmd) -> Result<Reply> {
    let exchange = exchange(control_port, token, cmd);
    let line = tokio::time::timeout(ASK_TIMEOUT, exchange)
        .await
        .context("the helper did not answer in time")??;
    parse_reply(&line)
}

async fn exchange(port: u16, token: &str, cmd: Cmd) -> Result<String> {
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
    let (read, mut write) = stream.into_split();
    write
        .write_all(format!("{token} {}\n", cmd.word()).as_bytes())
        .await?;
    let mut line = String::new();
    BufReader::new(read).read_line(&mut line).await?;
    Ok(line)
}

fn parse_reply(line: &str) -> Result<Reply> {
    let value: serde_json::Value = serde_json::from_str(line).context("bad answer")?;
    if let Some(why) = value.get("error") {
        anyhow::bail!("the helper refused: {why}");
    }
    let text = |key: &str| value.get(key).and_then(|v| v.as_str()).map(str::to_string);
    let state = text("state").context("no state in the answer")?;
    Ok(Reply {
        state,
        iface: text("iface").unwrap_or_default(),
    })
}
