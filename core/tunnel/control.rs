//! The control channel on 127.0.0.1: one line `<token> status|stop|reload`, one JSON line in answer.
//! Without the right token nothing happens.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

/// A request line longer than this is not ours.
const MAX_LINE: u64 = 512;
/// How long a client may take to send its line.
const READ_TIMEOUT: Duration = Duration::from_secs(5);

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

    /// The answer to one request line; `stop` cancels the helper's token.
    pub(crate) async fn answer(&self, line: &str) -> String {
        match self.parse(line) {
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

    fn parse(&self, line: &str) -> Result<Command, &'static str> {
        let mut parts = line.split_whitespace();
        let (token, word) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        if !same_text(token, &self.token) || parts.next().is_some() {
            return Err("bad token");
        }
        match word {
            "status" => Ok(Command::Status),
            "stop" => Ok(Command::Stop),
            "reload" => Ok(Command::Reload),
            _ => Err("unknown command"),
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

/// Comparison that does not stop at the first different byte.
fn same_text(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let diff = a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y));
    a.len() == b.len() && diff == 0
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

async fn talk(stream: tokio::net::TcpStream, control: &Control) -> std::io::Result<()> {
    let (read, mut write) = stream.into_split();
    let mut line = String::new();
    let mut reader = BufReader::new(read).take(MAX_LINE);
    let got = tokio::time::timeout(READ_TIMEOUT, reader.read_line(&mut line)).await;
    if !matches!(got, Ok(Ok(n)) if n > 0) {
        return Ok(());
    }
    let reply = control.answer(&line).await;
    write.write_all(format!("{reply}\n").as_bytes()).await
}
