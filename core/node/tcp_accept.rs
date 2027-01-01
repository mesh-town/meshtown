//! Accepting TCP connections from a listening socket that stays open after an accept error.

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use tokio::net::{TcpListener, TcpStream};

/// The wait after an accept error that is not about one connection, before the next try.
const ACCEPT_RETRY_PAUSE: Duration = Duration::from_secs(1);

/// An accepted connection and the address of its peer.
pub(crate) type Accepted = (TcpStream, SocketAddr);

/// A source of incoming connections.
pub(crate) trait Source: Send + Sync + 'static {
    /// The next connection.
    fn accept(&self) -> impl Future<Output = io::Result<Accepted>> + Send;
}

impl Source for TcpListener {
    fn accept(&self) -> impl Future<Output = io::Result<Accepted>> + Send {
        TcpListener::accept(self)
    }
}

/// A source and the memory of its last result.
pub(crate) struct Acceptor<S: Source> {
    source: S,
    /// The previous accept failed.
    failing: bool,
    /// Tells the journal about the first of the errors in a row.
    report: fn(&io::Error),
}

impl<S: Source> Acceptor<S> {
    pub(crate) fn new(source: S, report: fn(&io::Error)) -> Self {
        Acceptor {
            source,
            failing: false,
            report,
        }
    }

    /// The next connection. It waits until an accept succeeds; an error is followed by a pause unless it
    /// is about one connection.
    pub(crate) async fn next(&mut self) -> Accepted {
        loop {
            match self.source.accept().await {
                Ok(accepted) => {
                    self.failing = false;
                    return accepted;
                }
                Err(e) => {
                    self.report_once(&e);
                    wait_after(&e).await;
                }
            }
        }
    }

    fn report_once(&mut self, e: &io::Error) {
        if !std::mem::replace(&mut self.failing, true) {
            (self.report)(e);
        }
    }
}

/// An error of one connection leaves the socket able to accept the next one. A client can cause it.
fn is_connection_error(e: &io::Error) -> bool {
    use std::io::ErrorKind::{ConnectionAborted, ConnectionRefused, ConnectionReset};
    matches!(
        e.kind(),
        ConnectionAborted | ConnectionReset | ConnectionRefused
    )
}

/// Pauses after an error. After an error of one connection it only lets the other tasks run.
async fn wait_after(e: &io::Error) {
    if is_connection_error(e) {
        tokio::task::yield_now().await;
        return;
    }
    tokio::time::sleep(ACCEPT_RETRY_PAUSE).await;
}

#[cfg(test)]
#[path = "tcp_accept_tests.rs"]
mod tests;
