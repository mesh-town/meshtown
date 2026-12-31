//! One SOCKS5 connection: the greeting and the request head, the choice by command, the `CONNECT` transfer.

use std::time::Instant;

use anyhow::Result;
use tokio::net::TcpStream;

use super::{client_gone, ProxyConfig, NO_PROXY_NETWORK};
use crate::node::output::say;
use crate::proxy::front::NetDirectory;
use crate::proxy::open::{open_request, ClientKind};
use crate::proxy::outcome::{outcome_line, ProxyOutcome};
use crate::proxy::path::OpenedUpstream;
use crate::proxy::socks5;
use crate::proxy::{assoc, path};

/// Serves one SOCKS5 connection from the greeting to the end of the transfer. There is one route decision for
/// the whole connection and it does not depend on the target (a domain or an address);
/// a connection through an exit is closed if the exit is removed from `route.exits` while it is still open.
/// The greeting and the request bytes must arrive before `deadline`, otherwise the connection is closed silently.
/// `by_address` is the kind of a client whose login has no mark.
pub(super) async fn serve_socks5_connection(
    mut stream: TcpStream,
    cfg: Option<ProxyConfig>,
    nets: NetDirectory,
    deadline: tokio::time::Instant,
    by_address: ClientKind,
) -> Result<()> {
    // One timestamp for the whole serving: the summary line prints it.
    let started = Instant::now();
    let head = tokio::time::timeout_at(deadline, read_request_head(&mut stream)).await;
    let Ok(head) = head else {
        return Ok(());
    };
    let (login, raw) = head?;
    let request = match socks5::parse_socks5_request(&raw) {
        Ok(request) => request,
        Err(e) => {
            // The request was not parsed — there is no target, nothing to write a summary line about.
            say("socks", format!("request rejected: {e}"));
            socks5::write_reply(&mut stream, e.reply_code()).await?;
            return Ok(());
        }
    };
    let kind = client_kind(login, by_address);
    let Some(cfg) = cfg else {
        return serve_without_network(stream, request, (kind, started)).await;
    };
    dispatch_socks5_command(stream, cfg, nets, (kind, request), started).await
}

/// The client kind of the login. A login without a mark keeps the kind that the address of the client gives.
fn client_kind(login: socks5::Login, by_address: ClientKind) -> ClientKind {
    match login {
        socks5::Login::Direct => ClientKind::Direct,
        socks5::Login::Outside => ClientKind::Outside,
        socks5::Login::OutsideMember => ClientKind::OutsideMember,
        socks5::Login::Usual => by_address,
    }
}

/// A request that arrived while the proxy has no network. A `CONNECT` goes straight to the target if the strict
/// mode is off (the gateway of the exits excepted); everything else is refused.
async fn serve_without_network(
    stream: TcpStream,
    request: socks5::Request,
    (kind, started): (ClientKind, Instant),
) -> Result<()> {
    let bare = request.command == socks5::Command::Connect
        && !crate::proxy::pac_strict()
        && !(kind == ClientKind::Direct && is_gateway(&request));
    if bare {
        return serve_bare_connect(stream, request, (kind, started)).await;
    }
    let target = match request.command {
        socks5::Command::Connect => request.target.to_string(),
        socks5::Command::UdpAssociate => "udp associate".to_string(),
    };
    refuse_no_network(stream, &target, started).await
}

/// A `CONNECT` without a network: the same reply and transfer as `serve_connect`, on the bare route.
async fn serve_bare_connect(
    mut stream: TcpStream,
    request: socks5::Request,
    (kind, started): (ClientKind, Instant),
) -> Result<()> {
    let target_text = request.target.to_string();
    let opening = tokio::select! {
        opened = path::bare::open_bare(&request.target, request.port, (kind, "socks")) => Some(opened),
        () = client_gone(&stream) => None,
    };
    let outcome = match opening {
        None => ProxyOutcome::abandoned(),
        Some(Ok(opened)) => {
            socks5::write_reply(&mut stream, socks5::REP_OK).await?;
            path::bare::relay_bare(opened, stream, &[]).await
        }
        Some(Err(refused)) => {
            socks5::write_reply(&mut stream, socks5::REP_HOST_UNREACHABLE).await?;
            refused.outcome
        }
    };
    say(
        "socks",
        outcome_line(&target_text, &outcome, started.elapsed().as_millis()),
    );
    Ok(())
}

/// Hands a parsed request to the handler of its command.
async fn dispatch_socks5_command(
    stream: TcpStream,
    cfg: ProxyConfig,
    nets: NetDirectory,
    (kind, request): (ClientKind, socks5::Request),
    started: Instant,
) -> Result<()> {
    match request.command {
        socks5::Command::Connect if kind == ClientKind::Direct && is_gateway(&request) => {
            path::gateway::serve_direct_gateway(stream, &cfg, &nets, started).await
        }
        socks5::Command::Connect => {
            serve_connect(stream, cfg, nets, request, (kind, started)).await
        }
        socks5::Command::UdpAssociate if kind.closes_udp() => {
            refuse_outside_udp(stream, started).await
        }
        socks5::Command::UdpAssociate => {
            assoc::serve_associate(stream, cfg, nets, started, kind).await
        }
    }
}

/// Whether the request names the UDP gateway of the exits (the helper's UDP rides on it).
fn is_gateway(request: &socks5::Request) -> bool {
    crate::exit::is_gateway_target(&request.target.to_string(), request.port)
}

/// The greeting (with its reply), the route mark of the login and the raw bytes of the request.
async fn read_request_head(stream: &mut TcpStream) -> Result<(socks5::Login, Vec<u8>)> {
    let peer = stream.peer_addr()?.ip();
    let login = socks5::negotiate_auth_method(stream, peer).await?;
    Ok((login, socks5::read_request_bytes(stream).await?))
}

/// The reply and the journal line for a UDP association that an outside client asked for: there is none.
async fn refuse_outside_udp(mut stream: TcpStream, started: Instant) -> Result<()> {
    socks5::write_reply(&mut stream, socks5::REP_CMD_NOT_SUPPORTED).await?;
    let outcome = ProxyOutcome::refused("outside", crate::proxy::outside::CLOSED_REASON);
    say(
        "socks",
        outcome_line("udp associate", &outcome, started.elapsed().as_millis()),
    );
    Ok(())
}

/// The reply and the journal line for a request that arrived while the proxy has no network.
async fn refuse_no_network(mut stream: TcpStream, target: &str, started: Instant) -> Result<()> {
    socks5::write_reply(&mut stream, socks5::REP_HOST_UNREACHABLE).await?;
    let outcome = ProxyOutcome::refused("no route", NO_PROXY_NETWORK);
    say(
        "socks",
        outcome_line(target, &outcome, started.elapsed().as_millis()),
    );
    Ok(())
}

/// A `CONNECT` request: one route decision, the reply and the transfer to the end.
async fn serve_connect(
    mut stream: TcpStream,
    cfg: ProxyConfig,
    nets: NetDirectory,
    request: socks5::Request,
    (kind, started): (ClientKind, Instant),
) -> Result<()> {
    let target_text = request.target.to_string();
    let opening = tokio::select! {
        opened = open_request(&cfg, &nets, &request.target, request.port, kind, "socks") => Some(opened),
        () = client_gone(&stream) => None,
    };
    let outcome = match opening {
        None => ProxyOutcome::abandoned(),
        Some(Ok(opened)) => reply_and_relay(stream, opened, &cfg).await?,
        Some(Err(refused)) => {
            socks5::write_reply(&mut stream, socks5::REP_HOST_UNREACHABLE).await?;
            refused.outcome
        }
    };
    say(
        "socks",
        outcome_line(&target_text, &outcome, started.elapsed().as_millis()),
    );
    Ok(())
}

/// Tells the client the target is open and carries the bytes both ways to the end of the transfer.
async fn reply_and_relay(
    mut stream: TcpStream,
    opened: OpenedUpstream,
    cfg: &ProxyConfig,
) -> Result<ProxyOutcome> {
    socks5::write_reply(&mut stream, socks5::REP_OK).await?;
    Ok(path::relay_bytes(opened, &cfg.route, stream, &[]).await)
}

#[cfg(test)]
#[path = "socks_tests.rs"]
mod tests;
