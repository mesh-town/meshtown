//! A guest asks for a port of a site: the checks in a fixed order, then the lookup, the connection and the bytes.
//!
//! What it does: a member check, the name and port in the table, the audience, and only then a place for the
//! connection and the lookup of the name. The whole path runs next to the wait for "the access is gone".
//! What it does not do: it does not read the frame (`request_read`) and does not look up a name that is not in
//! the table.

use anyhow::Result;

use super::reach::reach_site_if_free;
use super::types::SiteState;
use crate::exit::splice;
use crate::node::output::say;
use crate::ports_sharing::frame::{
    port_code_text, SiteRequest, PORT_CODE_BUSY, PORT_CODE_CONNECT_FAILED, PORT_CODE_OK,
};
use crate::ports_sharing::places::take_or_refuse;
use crate::ports_sharing::server::{admit_port_request, refuse, send_reply_code, PortServer};
use crate::ports_sharing::withdraw::{until_withdrawn, Changes};
use crate::transport::net::{BoxRecv, BoxSend, PeerId};

/// Answers one site request. The order is fixed: a member, then the name and port in the table, then the
/// audience, then the place, then the lookup, then the connection.
pub(crate) async fn serve_site(
    server: PortServer,
    peer: PeerId,
    mut send: BoxSend,
    recv: BoxRecv,
    req: SiteRequest,
) -> Result<()> {
    let (name, port) = (req.name.clone(), req.port);
    let (mut changes, audience) =
        Changes::subscribe_site(&server.members, &server.sites, (&name, port));
    let is_member = server.members.is_member(peer);
    if let Err(code) = admit_port_request(is_member, audience.as_ref(), &peer) {
        let why = format!("site {name} port {port}: {}", port_code_text(code));
        return refuse(&mut send, &peer, &server.members, &why, code).await;
    }
    let still_open = site_check(&server, peer, name.clone(), port);
    let who = server.members.peer_label(peer);
    let work = open_site(server, peer, send, recv, req);
    match until_withdrawn(&mut changes, still_open, work).await {
        Some(done) => done,
        None => {
            say(
                "port",
                format!("{who}: site {name} port {port} access closed"),
            );
            Ok(())
        }
    }
}

/// The check "still open": the member list allows the peer and the peer is in the audience of the name and port.
fn site_check(server: &PortServer, peer: PeerId, name: String, port: u16) -> impl Fn() -> bool {
    let (sites, members) = (server.sites.clone(), server.members.clone());
    move || {
        let listed = sites.audience_of(&name, port);
        listed.is_some_and(|a| a.includes(&peer)) && members.access().allows(peer)
    }
}

/// A place, the lookup, the connection, the reply and the bytes; a failed lookup or connection sets the state of the row and refuses.
async fn open_site(
    server: PortServer,
    peer: PeerId,
    mut send: BoxSend,
    recv: BoxRecv,
    req: SiteRequest,
) -> Result<()> {
    let SiteRequest { name, port } = req;
    let who = server.members.peer_label(peer);
    let what = format!("site {name} port {port}");
    let limits = &server.places.tcp;
    let Some(_place) = take_or_refuse(limits, &mut send, peer, &server.members, &what).await?
    else {
        return Ok(());
    };
    let Some(found) = reach_site_if_free(&server.site_io, &name, port).await else {
        let why = format!("site {name} port {port}: too many lookups at one time");
        return refuse(&mut send, &peer, &server.members, &why, PORT_CODE_BUSY).await;
    };
    match found {
        Err(state) => {
            server.sites.set_state(&name, port, state);
            let why = format!("site {name} port {port}: {}", failure_text(state));
            refuse(
                &mut send,
                &peer,
                &server.members,
                &why,
                PORT_CODE_CONNECT_FAILED,
            )
            .await
        }
        Ok(tcp) => {
            send_reply_code(&mut send, PORT_CODE_OK).await?;
            server.sites.set_state(&name, port, SiteState::Ok);
            say("port", format!("{who}: site {name} port {port} opened"));
            let _ = splice(send, recv, tcp).await;
            Ok(())
        }
    }
}

fn failure_text(state: SiteState) -> &'static str {
    match state {
        SiteState::ClosedAddress => "the name leads only to closed addresses",
        _ => "the name has no address that answers",
    }
}
