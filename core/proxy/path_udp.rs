//! The route of a UDP association: direct, or a stream to the UDP gateway of an exit.
//! A child of `path`: it reuses `open_through_exits` and its refusal type.

use crate::exit;
use crate::node::output::{say, short_peer_id};
use crate::proxy::open::ClientKind;
use crate::proxy::route;
use crate::transport::net::{BoxRecv, BoxSend, PeerId};

use super::super::outcome::ProxyOutcome;
use super::super::serve::ProxyConfig;
use super::{open_through_exits, OpenRefused};

/// An open stream to the UDP gateway of an exit.
pub(crate) struct ExitLink {
    pub route_label: String,
    pub peer: PeerId,
    pub send: BoxSend,
    pub recv: BoxRecv,
}

/// Why no UDP route opened: the ready outcome, and whether the exits have no UDP gateway (SOCKS reply 7, else 1).
pub(crate) struct UdpRefusal {
    pub outcome: ProxyOutcome,
    pub no_udp: bool,
}

/// Where the datagrams of an association go.
pub(crate) enum UdpRoute {
    Exit(ExitLink),
    Direct,
}

/// The route of an association whose client may have marked it `direct`: then there is no choice.
pub(crate) async fn open_udp_route_for(
    cfg: &ProxyConfig,
    kind: ClientKind,
) -> Result<UdpRoute, UdpRefusal> {
    match kind {
        ClientKind::Direct => {
            say("route", "udp → direct (marked)");
            Ok(UdpRoute::Direct)
        }
        ClientKind::Usual | ClientKind::LocalNet { .. } => open_udp_route(cfg).await,
        ClientKind::Outside | ClientKind::OutsideMember => Err(failure(ProxyOutcome::refused(
            "outside",
            crate::proxy::outside::CLOSED_REASON,
        ))),
    }
}

/// Chooses the route of a UDP association. It writes the `route` line.
pub(crate) async fn open_udp_route(cfg: &ProxyConfig) -> Result<UdpRoute, UdpRefusal> {
    let (route, offline_fallback) = match cfg.route.choose_noted().await {
        Ok(chosen) => chosen,
        Err(e) => {
            say("udp", format!("{e:#}"));
            return Err(failure(ProxyOutcome::refused(
                "no route",
                "the exit list could not be read",
            )));
        }
    };
    let candidates = match route.candidates() {
        Ok(candidates) => candidates,
        Err(reason) => {
            say("route", format!("udp → refused: {reason}"));
            return Err(failure(ProxyOutcome::refused("no route", reason)));
        }
    };
    let Some(candidates) = candidates else {
        let note = if offline_fallback {
            " (chosen exits are offline)"
        } else {
            ""
        };
        say("route", format!("udp → direct{note}"));
        return Ok(UdpRoute::Direct);
    };
    say(
        "route",
        format!(
            "udp → exit {}",
            short_peer_id(&route::first_exit(&candidates))
        ),
    );
    open_exit_link(cfg, &candidates).await.map(UdpRoute::Exit)
}

/// Opens the gateway stream through the first candidate that has a UDP gateway.
pub(crate) async fn open_exit_link(
    cfg: &ProxyConfig,
    candidates: &[PeerId],
) -> Result<ExitLink, UdpRefusal> {
    open_through_exits(cfg, candidates, exit::UDPGW_HOST, exit::UDPGW_PORT)
        .await
        .map_err(UdpRefusal::from)
}

impl From<OpenRefused> for UdpRefusal {
    fn from(refused: OpenRefused) -> Self {
        UdpRefusal {
            no_udp: refused.gateway_refused,
            outcome: refused.outcome,
        }
    }
}

fn failure(outcome: ProxyOutcome) -> UdpRefusal {
    UdpRefusal {
        outcome,
        no_udp: false,
    }
}
