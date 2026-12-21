//! The set of page listeners: one socket per `Ipv4Addr`, one accept task per socket, one shared channel.

use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr};

use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::super::WebStartError;

/// Capacity of the channel from the accept tasks to the accept loop.
const CHANNEL_CAPACITY: usize = 64;

/// An accepted connection and the address of its peer.
pub(super) type Accepted = (TcpStream, SocketAddr);

/// The listening sockets of the page. Dropping the set stops the accept tasks.
pub(super) struct ListenerSet {
    tasks: BTreeMap<Ipv4Addr, JoinHandle<()>>,
    rx: mpsc::Receiver<Accepted>,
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
    let task = crate::node::output::spawn(accept_task(listener, tx));
    let tasks = BTreeMap::from([(ip, task)]);
    Ok((ListenerSet { tasks, rx }, bound_port))
}

impl ListenerSet {
    /// The next accepted connection; `None` when all accept tasks have ended.
    pub(super) async fn recv(&mut self) -> Option<Accepted> {
        self.rx.recv().await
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

/// Accepts connections on one socket and sends them to the shared channel.
async fn accept_task(listener: TcpListener, tx: mpsc::Sender<Accepted>) {
    loop {
        let Some(accepted) = accept_one(&listener).await else {
            continue;
        };
        if tx.send(accepted).await.is_err() {
            return;
        }
    }
}

/// One `accept()`; an error goes to the log and gives `None`.
async fn accept_one(listener: &TcpListener) -> Option<Accepted> {
    let accepted = listener.accept().await;
    if let Err(e) = &accepted {
        crate::node::output::say("web", format!("page: connection not accepted ({e})"));
    }
    accepted.ok()
}

#[cfg(test)]
#[path = "binds_tests.rs"]
mod tests;
