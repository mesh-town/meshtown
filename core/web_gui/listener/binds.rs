//! The set of page listeners: one socket per `Ipv4Addr`, one accept task per socket, one shared channel.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::super::WebStartError;

/// Capacity of the channel from the accept tasks to the accept loop.
const CHANNEL_CAPACITY: usize = 64;

/// The wait after an accept error that is not about one connection, before the next try.
const ACCEPT_RETRY_PAUSE: Duration = Duration::from_secs(1);

/// An accepted connection and the address of its peer.
pub(super) type Accepted = (TcpStream, SocketAddr);

/// A source of incoming connections.
pub(super) trait Source: Send + Sync + 'static {
    /// The next connection.
    fn accept(&self) -> impl Future<Output = std::io::Result<Accepted>> + Send;
}

impl Source for TcpListener {
    fn accept(&self) -> impl Future<Output = std::io::Result<Accepted>> + Send {
        TcpListener::accept(self)
    }
}

/// The listening sockets of the page. Dropping the set stops the accept tasks.
pub(super) struct ListenerSet {
    tasks: BTreeMap<Ipv4Addr, JoinHandle<()>>,
    tx: mpsc::Sender<Accepted>,
    rx: mpsc::Receiver<Accepted>,
    port: u16,
    /// Addresses whose bind failed and was reported; they stay silent while wanted.
    failed: BTreeSet<Ipv4Addr>,
}

/// What `apply` did to one address.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum BindEvent {
    Opened(Ipv4Addr),
    Closed(Ipv4Addr),
    Failed(Ipv4Addr, String),
}

/// The log line of an event.
pub(super) fn event_line(event: &BindEvent, port: u16) -> String {
    match event {
        BindEvent::Opened(ip) => format!("page: also open at http://{ip}:{port}"),
        BindEvent::Closed(ip) => format!("page: closed at {ip} (the address is gone)"),
        BindEvent::Failed(ip, why) => format!("page: can't open at {ip} ({why})"),
    }
}

/// Listens on `ip:port` and re-reads the actual port (random when `port == 0`).
pub(super) async fn bind_first(
    ip: Ipv4Addr,
    port: u16,
) -> Result<(ListenerSet, u16), WebStartError> {
    let bind_err = |e: std::io::Error| WebStartError::Bind {
        port,
        reason: format!("on {ip}: {e}"),
        kind: e.kind(),
    };
    let listener = TcpListener::bind((ip, port)).await.map_err(bind_err)?;
    let bound_port = listener.local_addr().map_err(bind_err)?.port();
    let (tx, rx) = mpsc::channel(CHANNEL_CAPACITY);
    let task = crate::node::output::spawn(accept_task(listener, tx.clone()));
    let set = ListenerSet {
        tasks: BTreeMap::from([(ip, task)]),
        tx,
        rx,
        port: bound_port,
        failed: BTreeSet::new(),
    };
    Ok((set, bound_port))
}

impl ListenerSet {
    /// The next accepted connection; `None` when all accept tasks have ended.
    pub(super) async fn recv(&mut self) -> Option<Accepted> {
        self.rx.recv().await
    }

    /// Opens the wanted addresses and closes the others. Each address is bound on the port of the set.
    pub(super) async fn apply(&mut self, want: &[Ipv4Addr]) -> Vec<BindEvent> {
        let mut events = self.close_unwanted(want).await;
        self.failed.retain(|ip| want.contains(ip));
        let new: Vec<Ipv4Addr> = want
            .iter()
            .filter(|ip| !self.tasks.contains_key(ip))
            .copied()
            .collect();
        for ip in new {
            events.extend(self.open_one(ip).await);
        }
        events
    }

    /// The open addresses without `127.0.0.1`.
    pub(super) fn open_addrs(&self) -> Vec<Ipv4Addr> {
        let others = self.tasks.keys().filter(|ip| !ip.is_loopback());
        others.copied().collect()
    }

    async fn close_unwanted(&mut self, want: &[Ipv4Addr]) -> Vec<BindEvent> {
        let gone: Vec<Ipv4Addr> = self
            .tasks
            .keys()
            .filter(|ip| !want.contains(ip))
            .copied()
            .collect();
        let mut events = Vec::new();
        for ip in gone {
            if let Some(task) = self.tasks.remove(&ip) {
                task.abort();
                let _ = task.await;
                events.push(BindEvent::Closed(ip));
            }
        }
        events
    }

    async fn open_one(&mut self, ip: Ipv4Addr) -> Option<BindEvent> {
        match TcpListener::bind((ip, self.port)).await {
            Ok(listener) => {
                self.failed.remove(&ip);
                let task = crate::node::output::spawn(accept_task(listener, self.tx.clone()));
                self.tasks.insert(ip, task);
                Some(BindEvent::Opened(ip))
            }
            Err(e) => self
                .failed
                .insert(ip)
                .then(|| BindEvent::Failed(ip, e.to_string())),
        }
    }

    /// Stops the accept tasks and waits for them. After it returns, no port of the set is open.
    pub(super) async fn close_all(&mut self) {
        for task in self.tasks.values() {
            task.abort();
        }
        for task in std::mem::take(&mut self.tasks).into_values() {
            let _ = task.await;
        }
    }
}

impl Drop for ListenerSet {
    fn drop(&mut self) {
        self.tasks.values().for_each(JoinHandle::abort);
    }
}

/// Accepts connections from one source and sends them to the shared channel.
async fn accept_task<S: Source>(source: S, tx: mpsc::Sender<Accepted>) {
    let mut failing = false;
    loop {
        let Some(accepted) = accept_one(&source, &mut failing).await else {
            continue;
        };
        if tx.send(accepted).await.is_err() {
            return;
        }
    }
}

/// One accept. An error gives `None`, after a pause unless it is about one connection; only the first of the
/// errors in a row goes to the log. `failing` tells that the previous accept failed.
async fn accept_one(source: &impl Source, failing: &mut bool) -> Option<Accepted> {
    match source.accept().await {
        Ok(accepted) => {
            *failing = false;
            Some(accepted)
        }
        Err(e) => {
            report_once(&e, failing);
            wait_after(&e).await;
            None
        }
    }
}

/// An error of one connection leaves the socket able to accept the next one. A client can cause it.
fn is_connection_error(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::{ConnectionAborted, ConnectionRefused, ConnectionReset};
    matches!(
        e.kind(),
        ConnectionAborted | ConnectionReset | ConnectionRefused
    )
}

/// Pauses after an error. After an error of one connection it only lets the other tasks run.
async fn wait_after(e: &std::io::Error) {
    if is_connection_error(e) {
        tokio::task::yield_now().await;
        return;
    }
    tokio::time::sleep(ACCEPT_RETRY_PAUSE).await;
}

fn report_once(e: &std::io::Error, failing: &mut bool) {
    if !std::mem::replace(failing, true) {
        crate::node::output::say("web", format!("page: connection not accepted ({e})"));
    }
}

#[cfg(test)]
#[path = "binds_tests.rs"]
mod tests;
