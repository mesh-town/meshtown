//! The SOCKS5 server of the service for the hold tunnel: it serves only the login `direct` (a program that is not
//! on the list), straight out through the physical interface; the UDP of those programs goes through the udpgw of
//! the node code. A program of the list has no login and is refused.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use crate::exit::ExitConfig;
use crate::iface_bind::{connect_tcp, OutIface};
use crate::node::output::say;
use crate::proxy::path::gateway::{local_exit_config, serve_local_gateway};
use crate::proxy::serve::DIRECT_TCP_CONNECT_TIMEOUT;
use crate::proxy::socks5::{self, Login, Request, Target};
use crate::site_checks::doh::{self, Resolver, DEFAULT_DOH};
use crate::site_checks::reachability::{CheckConfig, DEFAULT_USER_AGENT};
use crate::transport::net::PeerId;

/// The pause after a failed `accept`, so that a persistent error does not spin the loop.
const ACCEPT_PAUSE: Duration = Duration::from_millis(50);

/// The reply code "connection not allowed by ruleset".
const REP_NOT_ALLOWED: u8 = 2;

/// The gateway settings for the interface: the resolver and the sockets are bound to it, no host overrides.
pub(super) fn exit_config(iface: &str) -> Result<ExitConfig> {
    let out = OutIface::new(Some(iface));
    let limits = CheckConfig::default().limits;
    let resolver = Resolver::new(DEFAULT_DOH, limits, DEFAULT_USER_AGENT.to_string())
        .context("service resolver")?
        .with_fallback(out.clone());
    Ok(local_exit_config(
        Arc::new(resolver),
        Arc::new(HashMap::new()),
        out,
        crate::exit::InternalNet::default(),
    ))
}

/// Accepts connections until `stop`; each one is served on its own task.
pub(super) async fn serve(listener: TcpListener, config: ExitConfig, stop: CancellationToken) {
    loop {
        let accepted = tokio::select! {
            () = stop.cancelled() => return,
            accepted = listener.accept() => accepted,
        };
        let Ok((stream, _)) = accepted else {
            tokio::time::sleep(ACCEPT_PAUSE).await;
            continue;
        };
        let (config, stop) = (config.clone(), stop.clone());
        crate::node::output::spawn(async move {
            tokio::select! {
                () = stop.cancelled() => {}
                done = serve_one(stream, config) => log_failure(done),
            }
        });
    }
}

fn log_failure(done: Result<()>) {
    if let Err(e) = done {
        say("hold", format!("connection ended: {e:#}"));
    }
}

/// One connection: the greeting, the request, then the command.
async fn serve_one(mut stream: TcpStream, config: ExitConfig) -> Result<()> {
    let started = Instant::now();
    let peer = stream.peer_addr()?.ip();
    let login = socks5::negotiate_auth_method(&mut stream, peer).await?;
    let raw = socks5::read_request_bytes(&mut stream).await?;
    let request = match socks5::parse_socks5_request(&raw) {
        Ok(request) => request,
        Err(e) => return socks5::write_reply(&mut stream, e.reply_code()).await,
    };
    if login != Login::Direct {
        return socks5::write_reply(&mut stream, REP_NOT_ALLOWED).await;
    }
    serve_command(stream, config, request, started).await
}

/// `CONNECT` to the gateway target is the udpgw, any other `CONNECT` a direct connection, the rest is refused.
async fn serve_command(
    mut stream: TcpStream,
    config: ExitConfig,
    request: Request,
    started: Instant,
) -> Result<()> {
    if request.command != socks5::Command::Connect {
        let code = socks5::REP_CMD_NOT_SUPPORTED;
        return socks5::write_reply(&mut stream, code).await;
    }
    if crate::exit::is_gateway_target(&request.target.to_string(), request.port) {
        let me = PeerId::from_bytes(&[0; 32]).map_err(|e| anyhow!("own id: {e:?}"))?;
        return serve_local_gateway(stream, config, me, started).await;
    }
    connect_and_relay(stream, &config, &request).await
}

/// Opens the target on the interface, answers and carries the bytes both ways.
async fn connect_and_relay(
    mut stream: TcpStream,
    config: &ExitConfig,
    request: &Request,
) -> Result<()> {
    let opened = open(config, &request.target, request.port).await;
    let Some(mut upstream) = opened else {
        let code = socks5::REP_HOST_UNREACHABLE;
        return socks5::write_reply(&mut stream, code).await;
    };
    socks5::write_reply(&mut stream, socks5::REP_OK).await?;
    let _ = tokio::io::copy_bidirectional(&mut stream, &mut upstream).await;
    Ok(())
}

/// The target address (an IP as is, a name via the overrides and the resolver) and the connection to it.
async fn open(config: &ExitConfig, target: &Target, port: u16) -> Option<TcpStream> {
    let addr = match address_of(config, target, port).await {
        Ok(addr) => addr,
        Err(e) => {
            say("hold", format!("{e:#}"));
            return None;
        }
    };
    let connecting = connect_tcp(addr, config.iface.current());
    let tcp = timeout(DIRECT_TCP_CONNECT_TIMEOUT, connecting).await;
    match tcp {
        Ok(Ok(tcp)) => Some(tcp),
        _ => forget(config, target, addr),
    }
}

/// A failed attempt drops the cached address of a name.
fn forget(config: &ExitConfig, target: &Target, addr: SocketAddr) -> Option<TcpStream> {
    say("hold", format!("{addr}: connection did not open"));
    if let Target::Domain(domain) = target {
        config.resolver.forget(domain);
    }
    None
}

async fn address_of(config: &ExitConfig, target: &Target, port: u16) -> Result<SocketAddr> {
    let domain = match target {
        Target::Ip(ip) => return Ok(SocketAddr::new(*ip, port)),
        Target::Domain(domain) => domain,
    };
    if let Some(addr) = config.host_overrides.get(domain) {
        return Ok(*addr);
    }
    let addrs = config
        .resolver
        .resolve_cached(domain)
        .await
        .with_context(|| format!("{domain}: the resolver did not answer"))?;
    let ip = addrs.iter().copied().find(|a| !doh::is_unusable(*a));
    let ip = ip.ok_or_else(|| anyhow!("{domain}: no usable address"))?;
    Ok(SocketAddr::from((ip, port)))
}

#[cfg(test)]
#[path = "direct_tests.rs"]
mod tests;
