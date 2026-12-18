//! The UDP gateway for a connection marked `direct`: served by this node itself, its sockets on the direct interface.
//! A child of `path`: the exits serve the same frames for the members that ask them; here nobody is asked.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use anyhow::Result;
use tokio::io::split;
use tokio::net::TcpStream;

use crate::exit::{Clients, ExitConfig, ExitLimits, ExitTraffic};
use crate::iface_bind::OutIface;
use crate::members::membership::Members;
use crate::node::output::say;
use crate::proxy::front::NetDirectory;
use crate::proxy::serve::ProxyConfig;
use crate::proxy::sites::gateway_recv::gate_recv;
use crate::proxy::sites::gateway_send::gate_send;
use crate::proxy::socks5;
use crate::site_checks::doh::Resolver;
use crate::transport::net::{BoxRecv, BoxSend, PeerId};

use super::super::outcome::{outcome_line, ProxyOutcome};
use super::{OpenedUpstream, Upstream};

#[path = "path_gateway_tally.rs"]
mod tally;

#[cfg(test)]
#[path = "path_gateway_tests.rs"]
mod tests;

impl OpenedUpstream {
    /// The same connection with the filter of the guest's used names in front of its write half: a gateway frame
    /// to a used name is dropped there. A plain TCP connection becomes a stream, so that the filter has a place.
    pub(crate) fn gated(self, nets: &NetDirectory, tag: &'static str) -> OpenedUpstream {
        let gate = |send: BoxSend| gate_send(send, nets.clone(), tag);
        let upstream = match self.upstream {
            Upstream::Tcp(tcp) => {
                let (recv, send) = split(tcp);
                let (send, recv): (BoxSend, BoxRecv) = (Box::new(send), Box::new(recv));
                Upstream::Stream {
                    send: gate(send),
                    recv,
                }
            }
            Upstream::Exit { peer, send, recv } => Upstream::Exit {
                peer,
                send: gate(send),
                recv,
            },
            Upstream::Stream { send, recv } => Upstream::Stream {
                send: gate(send),
                recv,
            },
        };
        OpenedUpstream {
            route_label: self.route_label,
            upstream,
        }
    }
}

/// The gateway settings of this node's own direct traffic: the resolver, the interface of the direct route and the
/// internal network list of the node (the same list as the exit of the node),
/// no member list, none of the exit service's limits (the gateway does not take a slot) (the client is a program of this device).
fn local_config(cfg: &ProxyConfig) -> ExitConfig {
    local_exit_config(
        cfg.resolver.clone(),
        cfg.host_overrides.clone(),
        cfg.direct_iface.clone(),
        cfg.internal.clone(),
    )
}

/// The same settings from their four parts, for a caller that has no `ProxyConfig` (the tunnel service).
pub(crate) fn local_exit_config(
    resolver: Arc<Resolver>,
    host_overrides: Arc<HashMap<String, SocketAddr>>,
    iface: OutIface,
    internal: crate::exit::InternalNet,
) -> ExitConfig {
    ExitConfig {
        enabled: Arc::new(std::sync::atomic::AtomicBool::new(true)),
        members: Members::default(),
        list: Arc::new(OnceLock::new()),
        resolver,
        host_overrides,
        clients: Clients::default(),
        traffic: ExitTraffic::default(),
        limits: ExitLimits::process(),
        iface,
        tunnel_iface: OutIface::default(),
        internal,
    }
}

/// Answers the gateway request and serves its frames on the connection until the client closes it. A frame to a
/// name the guest uses (`nets`) never reaches the gateway.
pub(crate) async fn serve_direct_gateway(
    stream: TcpStream,
    cfg: &ProxyConfig,
    nets: &NetDirectory,
    started: Instant,
) -> Result<()> {
    let gate = |recv: BoxRecv| gate_recv(recv, nets.clone(), "socks");
    let (config, me) = (local_config(cfg), cfg.route.me());
    serve_gateway_stream(stream, (config, me), started, gate).await
}

/// The same for a caller that holds only the gateway settings and its own id: every frame reaches the gateway.
/// Only the tunnel service on macOS and Linux calls it.
#[cfg(all(feature = "tunnel", any(target_os = "macos", target_os = "linux")))]
pub(crate) async fn serve_local_gateway(
    stream: TcpStream,
    config: ExitConfig,
    me: PeerId,
    started: Instant,
) -> Result<()> {
    serve_gateway_stream(stream, (config, me), started, |recv| recv).await
}

/// Answers the request and serves the frames; `wrap` takes the read half before the gateway does.
async fn serve_gateway_stream(
    mut stream: TcpStream,
    (config, me): (ExitConfig, PeerId),
    started: Instant,
    wrap: impl FnOnce(BoxRecv) -> BoxRecv,
) -> Result<()> {
    tally::note_direct();
    socks5::write_reply(&mut stream, socks5::REP_OK).await?;
    let (recv, send) = split(stream);
    let (send, recv): (BoxSend, BoxRecv) = (Box::new(send), wrap(Box::new(recv)));
    crate::exit::serve_gateway(config, me, send, recv).await;
    let outcome = ProxyOutcome::success("direct".to_string(), 0, 0);
    say(
        "socks",
        outcome_line("udp gateway", &outcome, started.elapsed().as_millis()),
    );
    Ok(())
}
