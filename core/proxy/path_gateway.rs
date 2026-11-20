//! The UDP gateway for a connection marked `direct`: served by this node itself, its sockets on the direct interface.
//! A child of `path`: the exits serve the same frames for the members that ask them; here nobody is asked.

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use anyhow::Result;
use tokio::io::split;
use tokio::net::TcpStream;

use crate::exit::{Clients, ExitConfig, ExitLimits, ExitTraffic};
use crate::members::membership::Members;
use crate::node::output::say;
use crate::proxy::serve::ProxyConfig;
use crate::proxy::socks5;
use crate::transport::net::{BoxRecv, BoxSend};

use super::super::outcome::{outcome_line, ProxyOutcome};

/// The gateway settings of this node's own direct traffic: the resolver and the interface of the direct route,
/// no member list, none of the exit service's limits (the gateway does not take a slot) (the client is a program of this device).
fn local_config(cfg: &ProxyConfig) -> ExitConfig {
    ExitConfig {
        enabled: Arc::new(std::sync::atomic::AtomicBool::new(true)),
        members: Members::default(),
        list: Arc::new(OnceLock::new()),
        resolver: cfg.resolver.clone(),
        host_overrides: cfg.host_overrides.clone(),
        clients: Clients::default(),
        traffic: ExitTraffic::default(),
        limits: ExitLimits::process(),
        iface: cfg.direct_iface.clone(),
        tunnel_iface: crate::iface_bind::OutIface::default(),
    }
}

/// Answers the gateway request and serves its frames on the connection until the client closes it.
pub(crate) async fn serve_direct_gateway(
    mut stream: TcpStream,
    cfg: &ProxyConfig,
    started: Instant,
) -> Result<()> {
    say("route", "udp gateway → direct (marked)");
    socks5::write_reply(&mut stream, socks5::REP_OK).await?;
    let (recv, send) = split(stream);
    let (send, recv): (BoxSend, BoxRecv) = (Box::new(send), Box::new(recv));
    crate::exit::serve_gateway(local_config(cfg), cfg.route.me(), send, recv).await;
    let outcome = ProxyOutcome::success("direct".to_string(), 0, 0);
    say(
        "socks",
        outcome_line("udp gateway", &outcome, started.elapsed().as_millis()),
    );
    Ok(())
}
