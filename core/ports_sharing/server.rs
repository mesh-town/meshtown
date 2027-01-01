//! Handler of incoming connections on the publishing side (`meshtown/port/1`).
//!
//! What it does: for each stream — the permission check (a member and a published port), the request frame,
//! a connection to our own loopback and copying bytes.
//! A request of a site (frame version 3) goes to `sites::serve`; this file only picks the branch by the frame.
//! What it does not do: it does not write to the document (that is `announce`), it refuses nodes outside the `Nodes` list.
//! Links: the permission check — `Members`, the list — `PublishedPortsTable`, bytes — `crate::exit::splice`.

use std::sync::Arc;

use crate::transport::net::{
    BoxFuture, BoxRecv, BoxSend, PeerConn, PeerId, ServiceHandler, StreamPair,
};
use anyhow::{anyhow, Result};
use tokio::io::AsyncWriteExt;

use super::frame::{
    encode_port_reply, port_code_text, PORT_CODE_BAD_REQUEST, PORT_CODE_CONNECT_FAILED,
    PORT_CODE_NOT_PUBLISHED, PORT_CODE_OK, PORT_CODE_REFUSED,
};
use super::places::{take_or_refuse, Places, MAX_TCP_STREAMS_SERVED};
use super::request_read::{read_request, Request};
use super::sites::{serve_site, SiteIo, SitesTable};
use super::table::{LocalState, PublishedPortsTable, Share};
pub use super::target::{connect_loopback_port, LOCAL_CONNECT_TIMEOUT};
use super::target::{same_address, Remap, ShareTarget};
use super::types::{Audience, Proto};
use super::udp::{serve_udp_stream_via, UdpSession, MAX_UDP_SESSIONS_SERVED, SERVE_IDLE};
use super::withdraw::{until_withdrawn, Changes};
use crate::exit::{splice, Direction, ExitTraffic, KeyedLineRate};
use crate::members::membership::Members;
use crate::node::output::say;

/// Handler of incoming connections of the `PORT` service; it does not hold the stack (a clone keeps the last one from leaving).
#[derive(Clone)]
pub struct PortServer {
    pub members: Members,
    pub table: PublishedPortsTable,
    /// Places of the served TCP streams and UDP sessions.
    pub(crate) places: Places,
    /// Pacing of the "UDP port opened" log line per member and port.
    pub(crate) udp_lines: Arc<KeyedLineRate<(PeerId, u16)>>,
    /// Where the bytes of incoming connections are counted as "through us".
    pub(crate) traffic: ExitTraffic,
    /// Changes the address of a device just before the connection; the normal value changes nothing.
    pub(crate) dial_at: Remap,
    /// The sites we share: the list that decides which names a guest may ask for.
    pub(crate) sites: SitesTable,
    /// Address check, name lookup and connection of a site request; the normal value uses the system.
    pub(crate) site_io: SiteIo,
}

impl PortServer {
    /// A handler with the normal address, lookup and connection functions, no sites and places of its own.
    pub(crate) fn base(
        members: Members,
        table: PublishedPortsTable,
        traffic: ExitTraffic,
    ) -> PortServer {
        PortServer {
            members,
            table,
            places: Places::new(MAX_TCP_STREAMS_SERVED, MAX_UDP_SESSIONS_SERVED as u64),
            udp_lines: Arc::default(),
            traffic,
            dial_at: same_address,
            sites: SitesTable::new(Vec::new()),
            site_io: SiteIo::normal(),
        }
    }
}

/// Ports handler for `NetStack`; incoming connections are counted in `traffic`. It shares no sites.
pub fn port_service_counted(
    members: Members,
    table: PublishedPortsTable,
    traffic: ExitTraffic,
) -> Arc<dyn ServiceHandler> {
    Arc::new(PortServer::base(members, table, traffic))
}

/// Like `port_service_counted`, and it also serves the names of `sites`. The node uses it: its places are
/// those of the process.
pub fn port_service_with_sites(
    members: Members,
    table: PublishedPortsTable,
    sites: SitesTable,
    traffic: ExitTraffic,
) -> Arc<dyn ServiceHandler> {
    Arc::new(PortServer {
        places: Places::process(),
        sites,
        ..PortServer::base(members, table, traffic)
    })
}

/// Like `port_service_counted`, with the address changed before the connection (tests point a private
/// address at a listener on loopback).
#[cfg(test)]
pub(crate) fn port_service_dialing(
    members: Members,
    table: PublishedPortsTable,
    dial_at: Remap,
) -> Arc<dyn ServiceHandler> {
    Arc::new(PortServer {
        dial_at,
        ..PortServer::base(members, table, Default::default())
    })
}

impl ServiceHandler for PortServer {
    fn handle(&self, conn: Arc<dyn PeerConn>) -> BoxFuture<'static, ()> {
        Box::pin(serve_conn(self.clone(), conn))
    }
}

/// Accepts the connection's streams; any `accept` error is a quiet end of the loop.
async fn serve_conn(server: PortServer, conn: Arc<dyn PeerConn>) {
    let peer = conn.peer();
    server.traffic.watch(conn.clone(), Direction::ThroughUs);
    while let Ok(pair) = conn.accept().await {
        spawn_stream(&server, peer, pair);
    }
}

/// Its own stream for each request — outside the accept loop.
fn spawn_stream(server: &PortServer, peer: PeerId, pair: StreamPair) {
    let server = server.clone();
    crate::node::output::spawn(async move {
        if let Err(e) = serve_stream(server, peer, pair.send, pair.recv).await {
            say(
                "port",
                format!(
                    "{}: stream closed: {e:#}",
                    crate::node::output::short_peer_id(&peer)
                ),
            );
        }
    });
}

/// The right to a port: not a member — refusal; no publication — "not published"; `All` — admits;
/// `Nodes` — admits a node from the list, refuses the rest, and everyone if the list is empty.
pub(crate) fn admit_port_request(
    is_member: bool,
    audience: Option<&Audience>,
    peer: &PeerId,
) -> Result<(), u8> {
    if !is_member {
        return Err(PORT_CODE_REFUSED);
    }
    match audience {
        None => Err(PORT_CODE_NOT_PUBLISHED),
        Some(a) if a.includes(peer) => Ok(()),
        Some(_) => Err(PORT_CODE_REFUSED),
    }
}

/// The permission check of `admit_port_request`, and on success the target the port leads to.
fn admit_share(is_member: bool, share: Option<Share>, peer: &PeerId) -> Result<ShareTarget, u8> {
    admit_port_request(is_member, share.as_ref().map(|s| &s.audience), peer)?;
    share.map(|s| s.target).ok_or(PORT_CODE_NOT_PUBLISHED)
}

pub(super) async fn send_reply_code(send: &mut BoxSend, code: u8) -> Result<()> {
    send.write_all(&encode_port_reply(code))
        .await
        .map_err(|e| anyhow!("reply not sent: {e}"))?;
    Ok(())
}

/// Refusal: a `[port]` log line and a reply with the code.
pub(super) async fn refuse(
    send: &mut BoxSend,
    peer: &PeerId,
    members: &Members,
    why: &str,
    code: u8,
) -> Result<()> {
    say("port", format!("{}: {why}", members.peer_label(*peer)));
    send_reply_code(send, code).await
}

/// Answers one request and, if everything checks out, copies bytes.
async fn serve_stream(
    server: PortServer,
    peer: PeerId,
    mut send: BoxSend,
    mut recv: BoxRecv,
) -> Result<()> {
    let req = match read_request(&mut recv).await {
        Some(Request::Port(req)) => req,
        Some(Request::Site(req)) => return serve_site(server, peer, send, recv, req).await,
        None => {
            return refuse(
                &mut send,
                &peer,
                &server.members,
                "request could not be parsed",
                PORT_CODE_BAD_REQUEST,
            )
            .await;
        }
    };
    let port = req.port;
    let (mut changes, share) =
        Changes::subscribe(&server.members, &server.table, (req.proto, port));
    let is_member = server.members.is_member(peer);
    let target = match admit_share(is_member, share, &peer) {
        Ok(target) => target,
        Err(code) => {
            let why = format!("port {port}: {}", port_code_text(code));
            return refuse(&mut send, &peer, &server.members, &why, code).await;
        }
    };
    let branch = req
        .proto
        .pick::<ServeBranch>(serve_tcp_boxed, serve_udp_boxed);
    let still_open = super::withdraw::access_check(&server, peer, req.proto, port, target);
    let work = branch(server.clone(), peer, send, recv, (port, target));
    match until_withdrawn(&mut changes, still_open, work).await {
        Some(done) => done,
        None => {
            let who = server.members.peer_label(peer);
            say("port", format!("{who}: port {port} access closed"));
            Ok(())
        }
    }
}

/// One protocol branch of `serve_stream`: the request is already admitted.
type ServeBranch =
    fn(PortServer, PeerId, BoxSend, BoxRecv, (u16, ShareTarget)) -> BoxFuture<'static, Result<()>>;

fn serve_tcp_boxed(
    server: PortServer,
    peer: PeerId,
    send: BoxSend,
    recv: BoxRecv,
    served: (u16, ShareTarget),
) -> BoxFuture<'static, Result<()>> {
    Box::pin(async move { serve_tcp(&server, peer, send, recv, served).await })
}

fn serve_udp_boxed(
    server: PortServer,
    peer: PeerId,
    send: BoxSend,
    recv: BoxRecv,
    served: (u16, ShareTarget),
) -> BoxFuture<'static, Result<()>> {
    Box::pin(async move { serve_udp(&server, peer, send, recv, served).await })
}

/// TCP branch: a place, a connection to the target and copying bytes.
async fn serve_tcp(
    server: &PortServer,
    peer: PeerId,
    mut send: BoxSend,
    recv: BoxRecv,
    (port, target): (u16, ShareTarget),
) -> Result<()> {
    let what = format!("port {port}");
    let limits = &server.places.tcp;
    let Some(_place) = take_or_refuse(limits, &mut send, peer, &server.members, &what).await?
    else {
        return Ok(());
    };
    let Some(tcp) = target.connect_tcp_via(server.dial_at).await else {
        server
            .table
            .set_local_state(Proto::Tcp, port, target, LocalState::Refused);
        let why = format!("port {port} {}", refusal_text(target));
        return refuse(
            &mut send,
            &peer,
            &server.members,
            &why,
            PORT_CODE_CONNECT_FAILED,
        )
        .await;
    };
    send_reply_code(&mut send, PORT_CODE_OK).await?;
    server
        .table
        .set_local_state(Proto::Tcp, port, target, LocalState::Ok);
    say(
        "port",
        format!("{}: port {port} opened", server.members.peer_label(peer)),
    );
    let _ = splice(send, recv, tcp).await;
    Ok(())
}

/// UDP branch: a session place, the reply, then datagrams in frames until the stream ends. No local check:
/// a UDP port cannot be probed.
async fn serve_udp(
    server: &PortServer,
    peer: PeerId,
    mut send: BoxSend,
    recv: BoxRecv,
    (port, target): (u16, ShareTarget),
) -> Result<()> {
    if !target.is_open() {
        let why = format!("port {port}/udp {}", refusal_text(target));
        return refuse(
            &mut send,
            &peer,
            &server.members,
            &why,
            PORT_CODE_CONNECT_FAILED,
        )
        .await;
    }
    let what = format!("port {port}/udp");
    let limits = &server.places.udp;
    let Some(place) = take_or_refuse(limits, &mut send, peer, &server.members, &what).await? else {
        return Ok(());
    };
    send_reply_code(&mut send, PORT_CODE_OK).await?;
    if let Some(line) = udp_opened_line(server, peer, port, std::time::Instant::now()) {
        say("port", line);
    }
    let session = UdpSession::new(send, recv, SERVE_IDLE, Some(Box::new(place)));
    serve_udp_stream_via(session, target, server.dial_at).await;
    Ok(())
}

#[path = "server_log.rs"]
mod server_log;
use server_log::{refusal_text, udp_opened_line};

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "server_stream_tests.rs"]
mod stream_tests;

#[cfg(test)]
#[path = "server_udp_tests.rs"]
mod udp_tests;

#[cfg(test)]
#[path = "server_places_tests.rs"]
mod places_tests;

#[cfg(test)]
#[path = "server_traffic_tests.rs"]
mod traffic_tests;
