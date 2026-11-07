//! The control channel on 127.0.0.1. The token never crosses it: the helper sends a fresh nonce, the client answers
//! `<mac> <nonce> <cmd>` signed with the token, the helper answers `<json> <mac>` signed the same way. A request with
//! a wrong signature is dropped without a word.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ring::rand::{SecureRandom, SystemRandom};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

/// A request line longer than this is not ours.
const MAX_LINE: u64 = 512;
/// How long a client may take to send its line.
const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// Domain label of a request signature.
const LABEL_REQUEST: u8 = b'c';
/// Domain label of an answer signature.
const LABEL_REPLY: u8 = b'h';

/// A fresh random nonce: 16 bytes as 32 hex characters.
pub(crate) fn new_nonce() -> std::io::Result<String> {
    let mut bytes = [0u8; 16];
    let failed = |_| std::io::Error::other("no random numbers for a nonce");
    SystemRandom::new().fill(&mut bytes).map_err(failed)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Key derivation context of the channel signatures.
const KEY_CONTEXT: &str = "meshtown tunnel control v1";

/// Whether `s` is a nonce as `new_nonce` makes it: 32 hex characters. The signature joins its parts without
/// separators, so a part of a variable length could be split differently by a man in the middle.
pub(crate) fn is_nonce(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The signature of `label` and `parts` in order, keyed by the token.
pub(crate) fn mac(token: &str, label: u8, parts: &[&str]) -> blake3::Hash {
    let key = blake3::derive_key(KEY_CONTEXT, token.as_bytes());
    let mut hasher = blake3::Hasher::new_keyed(&key);
    hasher.update(&[label]);
    parts.iter().for_each(|p| {
        hasher.update(p.as_bytes());
    });
    hasher.finalize()
}

/// The request signature of a client.
pub(crate) fn request_mac(token: &str, nonce_h: &str, nonce_c: &str, cmd: &str) -> blake3::Hash {
    mac(token, LABEL_REQUEST, &[nonce_h, nonce_c, cmd])
}

/// The answer signature of the helper.
pub(crate) fn reply_mac(token: &str, nonce_c: &str, cmd: &str, json: &str) -> blake3::Hash {
    mac(token, LABEL_REPLY, &[nonce_c, cmd, json])
}

/// Whether `hex` is exactly the signature `expected`; the comparison is of the hashes, in constant time.
pub(crate) fn mac_matches(hex: &str, expected: blake3::Hash) -> bool {
    blake3::Hash::from_hex(hex).is_ok_and(|got| got == expected)
}

/// What the channel works with.
#[derive(Clone)]
pub(crate) struct Control {
    token: Arc<str>,
    stop: CancellationToken,
    /// The physical interface of the default route outside our own tunnel.
    iface: Arc<Mutex<String>>,
}

/// A command of the channel.
enum Command {
    Status,
    Stop,
    Reload,
}

impl Control {
    pub(crate) fn new(token: &str, stop: CancellationToken, iface: &str) -> Self {
        Self {
            token: token.into(),
            stop,
            iface: Arc::new(Mutex::new(iface.to_string())),
        }
    }

    fn status_json(&self, state: &str) -> String {
        let iface = self.iface.lock().map(|g| g.clone()).unwrap_or_default();
        serde_json::json!({ "state": state, "iface": iface }).to_string()
    }

    fn status_now(&self) -> String {
        let state = if self.stop.is_cancelled() {
            "stopping"
        } else {
            "running"
        };
        self.status_json(state)
    }

    /// The answer to one verified command; `stop` cancels the helper's token.
    pub(crate) async fn answer(&self, cmd: &str) -> String {
        match parse(cmd) {
            Err(why) => serde_json::json!({ "error": why }).to_string(),
            Ok(Command::Status) => self.status_now(),
            Ok(Command::Stop) => {
                self.stop.cancel();
                self.status_json("stopping")
            }
            Ok(Command::Reload) => {
                self.reload().await;
                self.status_now()
            }
        }
    }

    /// Looks for the physical interface again (the route may have moved to another network).
    async fn reload(&self) {
        let previous = self.iface.lock().map(|g| g.clone()).unwrap_or_default();
        let now = super::guard::refreshed_iface(&previous).await;
        if let Ok(mut g) = self.iface.lock() {
            *g = now;
        }
    }
}

fn parse(word: &str) -> Result<Command, &'static str> {
    match word {
        "status" => Ok(Command::Status),
        "stop" => Ok(Command::Stop),
        "reload" => Ok(Command::Reload),
        _ => Err("unknown command"),
    }
}

/// Serves the channel until the helper stops.
pub(crate) async fn serve(listener: TcpListener, control: Control) {
    loop {
        tokio::select! {
            _ = control.stop.cancelled() => return,
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { continue };
                let control = control.clone();
                crate::node::output::spawn(async move { let _ = talk(stream, &control).await; });
            }
        }
    }
}

/// One request line `<mac> <nonce> <cmd>` checked against the helper's nonce; `None` if it is not ours.
fn verified<'a>(token: &str, nonce_h: &str, line: &'a str) -> Option<(&'a str, &'a str)> {
    let mut parts = line.split_whitespace();
    let (mac, nonce_c, cmd) = (parts.next()?, parts.next()?, parts.next()?);
    let right = request_mac(token, nonce_h, nonce_c, cmd);
    let ours = is_nonce(nonce_c) && parts.next().is_none() && mac_matches(mac, right);
    ours.then_some((nonce_c, cmd))
}

async fn talk(stream: tokio::net::TcpStream, control: &Control) -> std::io::Result<()> {
    let (read, mut write) = stream.into_split();
    let nonce_h = new_nonce()?;
    write.write_all(format!("{nonce_h}\n").as_bytes()).await?;
    let mut line = String::new();
    let mut reader = BufReader::new(read).take(MAX_LINE);
    let got = tokio::time::timeout(READ_TIMEOUT, reader.read_line(&mut line)).await;
    if !matches!(got, Ok(Ok(n)) if n > 0) {
        return Ok(());
    }
    let Some((nonce_c, cmd)) = verified(&control.token, &nonce_h, &line) else {
        return Ok(());
    };
    let json = control.answer(cmd).await;
    let sign = reply_mac(&control.token, nonce_c, cmd, &json);
    write.write_all(format!("{json} {sign}\n").as_bytes()).await
}
