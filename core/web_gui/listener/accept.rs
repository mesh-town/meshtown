//! The accept loop and `WebHandle::shutdown`.

use std::sync::Arc;

use super::super::auth::access::is_client_allowed;
use super::super::auth::iface_os::current_view;
use super::super::http::{serve_connection, ConnInfo};
use super::super::{WebHandle, WebShared};
use super::binds::{event_line, Accepted, BindEvent, ListenerSet};
use super::limits::{Place, Places};

/// Connection addresses; `None` — the peer is not admitted by the current mode or there is no local address:
/// the socket is closed without reading and without a log line.
fn conn_info(
    stream: &tokio::net::TcpStream,
    client_addr: std::net::SocketAddr,
    shared: &WebShared,
) -> Option<ConnInfo> {
    let local = stream.local_addr().ok()?;
    let conn = ConnInfo { client_addr, local };
    let allowed = is_client_allowed(shared.auth.access(), client_addr.ip());
    let iface_ok = allowed && shared.auth.iface_verdict(&current_view(), &conn).allows();
    iface_ok.then_some(conn)
}

/// The place of an admitted connection; the limits count the client address.
fn place_for(places: &Places, conn: &ConnInfo) -> Option<Place> {
    places.take(conn.client_addr.ip())
}

/// Serves an accepted connection in its own task when the peer is admitted and a place is free; otherwise
/// drops the socket without reading and without a log line. The task holds the place until it ends.
fn serve_accepted(
    (stream, peer): Accepted,
    conns: &mut tokio::task::JoinSet<()>,
    places: &Places,
    router: &axum::Router,
    shared: &WebShared,
) {
    let Some(conn) = conn_info(&stream, peer, shared) else {
        return;
    };
    let Some(place) = place_for(places, &conn) else {
        return;
    };
    let router = router.clone();
    crate::node::output::spawn_in(conns, async move {
        serve_connection(stream, conn, router).await;
        drop(place);
    });
}

/// The addresses the page should listen on now: loopback and the addresses of open networks.
pub(super) fn wanted_addrs(shared: &WebShared) -> Vec<std::net::Ipv4Addr> {
    let mut want = vec![std::net::Ipv4Addr::LOCALHOST];
    want.extend(shared.auth.page_addrs().into_iter().map(|(_, ip)| ip));
    want
}

/// Writes the events to the log; `failed_only` skips the others (the start line already lists them).
pub(super) fn print_events(events: &[BindEvent], port: u16, failed_only: bool) {
    let shown = events
        .iter()
        .filter(|e| !failed_only || matches!(e, BindEvent::Failed(..)));
    for event in shown {
        crate::node::output::say("web", event_line(event, port));
    }
}

/// Compares the open addresses with the wanted ones and logs the changes.
async fn rebind(listeners: &mut ListenerSet, shared: &WebShared) {
    let events = listeners.apply(&wanted_addrs(shared)).await;
    print_events(&events, shared.port(), false);
}

/// Period of the address check.
const REBIND_PERIOD: std::time::Duration = std::time::Duration::from_secs(5);

/// The connection accept loop: five `select!` branches (stop signal, new connection, address check by timer and by signal, collecting
/// finished tasks), then draining started connections with the `drain` deadline and `abort_all()` when
/// it is exceeded. The hand-written accept loop + `JoinSet`/`abort_all` is intentional, not the ready-made
/// graceful shutdown mechanism from `hyper_util::server::graceful` (its combination with a hand-written accept loop
/// was not verified by an axum probe).
pub(super) async fn accept_loop(
    mut listeners: ListenerSet,
    router: axum::Router,
    shared: Arc<WebShared>,
    mut stop_rx: tokio::sync::watch::Receiver<bool>,
    drain: std::time::Duration,
) {
    let mut conns: tokio::task::JoinSet<()> = tokio::task::JoinSet::new();
    let places = Places::default();
    let mut tick =
        tokio::time::interval_at(tokio::time::Instant::now() + REBIND_PERIOD, REBIND_PERIOD);

    loop {
        tokio::select! {
            biased;

            changed = stop_rx.changed() => {
                match changed {
                    Err(_) => break,
                    Ok(()) => {
                        if *stop_rx.borrow() {
                            break;
                        }
                    }
                }
            }

            accepted = listeners.recv() => {
                match accepted {
                    Some(accepted) => serve_accepted(accepted, &mut conns, &places, &router, &shared),
                    None => break,
                }
            }

            _ = tick.tick() => rebind(&mut listeners, &shared).await,

            () = shared.rebind.notified() => rebind(&mut listeners, &shared).await,

            Some(_) = conns.join_next(), if !conns.is_empty() => {}
        }
    }

    // Before the port is free: a connection that stays open must not prove anything for its next owner.
    shared.close_page();
    listeners.close_all().await;

    let drained =
        tokio::time::timeout(drain, async { while conns.join_next().await.is_some() {} }).await;

    if drained.is_err() {
        let n = conns.len();
        conns.abort_all();
        while conns.join_next().await.is_some() {}
        crate::node::output::say("web", format!("page: {n} connections aborted on stop"));
    }

    crate::node::output::say("web", "page stopped");
}

/// Margin on top of `deadline` for the shutdown tail: covers a late wake-up of `accept_loop`
/// (a worker thread busy with another task) and the tail after draining — `abort_all`, `join_next`, two
/// `output::say` calls. The connection drain itself fits in `deadline` if `deadline ≥ drain`. An implementation detail
/// of `shutdown`, not a startup setting.
/// The value is fixed in code.
const SHUTDOWN_GRACE: std::time::Duration = std::time::Duration::from_millis(200);

impl WebHandle {
    /// Asks the accept loop to stop and waits for it to finish for no longer than `deadline` plus a small
    /// margin for the shutdown tail (`SHUTDOWN_GRACE`) — it covers only a late wake-up
    /// of the accept loop and the tail after draining (`abort_all`, `join_next`, two `output::say` calls); the connection
    /// drain itself fits in `deadline`. `true` — the task finished in time (successfully or with
    /// a panic), `false` — it didn't make it. To get `true` with hanging connections, `deadline`
    /// must be no less than the `drain` the listener was started with. There is no separate `Drop`: a dropped
    /// `WebHandle` drops `stop`, `changed()` in the loop returns `Err`, and shutdown follows the same path.
    pub async fn shutdown(self, deadline: std::time::Duration) -> bool {
        let _ = self.stop.send_replace(true);
        tokio::time::timeout(deadline.saturating_add(SHUTDOWN_GRACE), self.task)
            .await
            .is_ok()
    }
}

#[cfg(test)]
#[path = "accept_tests.rs"]
mod tests;
