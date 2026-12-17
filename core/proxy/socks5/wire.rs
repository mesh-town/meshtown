//! The SOCKS5 server's I/O: the greeting, reading the request, the reply. The frames and their parsing are in
//! `super::frame`.

use std::net::{IpAddr, SocketAddrV4};

use anyhow::{bail, Context, Result};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::frame::{
    encode_socks5_reply, encode_socks5_reply_bound, ATYP_DOMAIN, ATYP_IPV4, ATYP_IPV6,
    METHOD_NO_ACCEPTABLE, METHOD_NO_AUTH, METHOD_USER_PASS, VERSION,
};

/// The route the client asked for with its login (RFC 1929).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Login {
    /// No authentication: the node's usual route.
    Usual,
    /// The login `direct`: this connection (and the UDP gateway on it) goes out from this node, bypassing the exits.
    Direct,
    /// The login `outside`: a client that is not a member. Everything inside the mesh is closed to it.
    Outside,
    /// The login `outside-member`: an outside client that has the rights of a member node, except the closed
    /// addresses of this computer and the UDP.
    OutsideMember,
}

/// The login that marks a connection as direct.
pub const DIRECT_LOGIN: &str = "direct";

/// The login that marks a client from outside the mesh.
pub const OUTSIDE_LOGIN: &str = "outside";

/// The login that marks an outside client with the rights of a member node.
pub const OUTSIDE_MEMBER_LOGIN: &str = "outside-member";

/// Reads the client's greeting and answers it. A client that offers the login/password method gets it: the login
/// `direct` marks the direct route when the client is on this machine (`peer` is loopback), `outside` marks an
/// outside client from any address, any other login (or `direct` from elsewhere) takes the usual route, any password. Otherwise "no authentication" if offered.
pub async fn negotiate_auth_method<S>(stream: &mut S, peer: IpAddr) -> Result<Login>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let methods = read_auth_methods(stream).await?;
    if methods.contains(&METHOD_USER_PASS) {
        stream
            .write_all(&[VERSION, METHOD_USER_PASS])
            .await
            .context("reply to the greeting")?;
        return read_login(stream, peer).await;
    }
    answer_auth_method(stream, &methods).await?;
    Ok(Login::Usual)
}

/// The login/password sub-negotiation: version 1, login, password. Any login is accepted; only `direct` from
/// loopback and `outside` from any address change the route.
async fn read_login<S>(stream: &mut S, peer: IpAddr) -> Result<Login>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut ver = [0u8; 1];
    stream.read_exact(&mut ver).await.context("login")?;
    let login = read_counted(stream).await.context("login")?;
    let _password = read_counted(stream).await.context("password")?;
    if ver[0] != 1 {
        let _ = stream.write_all(&[1, 1]).await;
        bail!("the login sub-negotiation version is not 1");
    }
    stream
        .write_all(&[1, 0])
        .await
        .context("reply to the login")?;
    Ok(login_kind(&login, peer))
}

/// The kind of client a login names. `outside` and `outside-member` only narrow the rights, so any address may use it.
fn login_kind(login: &[u8], peer: IpAddr) -> Login {
    if login == OUTSIDE_LOGIN.as_bytes() {
        return Login::Outside;
    }
    if login == OUTSIDE_MEMBER_LOGIN.as_bytes() {
        return Login::OutsideMember;
    }
    match login == DIRECT_LOGIN.as_bytes() && peer.to_canonical().is_loopback() {
        true => Login::Direct,
        false => Login::Usual,
    }
}

/// A length byte and that many bytes.
async fn read_counted<S>(stream: &mut S) -> Result<Vec<u8>>
where
    S: AsyncRead + Unpin,
{
    let mut len = [0u8; 1];
    stream.read_exact(&mut len).await?;
    let mut bytes = vec![0u8; usize::from(len[0])];
    stream.read_exact(&mut bytes).await?;
    Ok(bytes)
}

/// Reads the version, the method count and the list of authentication methods the client offers.
async fn read_auth_methods<S>(stream: &mut S) -> Result<Vec<u8>>
where
    S: AsyncRead + Unpin,
{
    let mut head = [0u8; 2];
    stream.read_exact(&mut head).await.context("greeting")?;
    if head[0] != VERSION {
        bail!("this is not SOCKS5: version {}", head[0]);
    }
    let count = usize::from(head[1]);
    if count == 0 {
        bail!("the client sent no authentication methods");
    }
    let mut methods = vec![0u8; count];
    stream
        .read_exact(&mut methods)
        .await
        .context("list of authentication methods")?;
    Ok(methods)
}

/// Picks "no authentication" if the client offers it, otherwise tells it nothing is acceptable.
async fn answer_auth_method<S>(stream: &mut S, methods: &[u8]) -> Result<()>
where
    S: AsyncWrite + Unpin,
{
    if !methods.contains(&METHOD_NO_AUTH) {
        let _ = stream.write_all(&[VERSION, METHOD_NO_ACCEPTABLE]).await;
        bail!("the client cannot work without authentication");
    }
    stream
        .write_all(&[VERSION, METHOD_NO_AUTH])
        .await
        .context("reply to the greeting")?;
    Ok(())
}

/// Reads the request bytes — exactly as many as the frame has. Parsed by `super::frame::parse_socks5_request`.
/// An unknown address type is not read past four bytes: parsing will refuse it anyway.
pub async fn read_request_bytes<S>(stream: &mut S) -> Result<Vec<u8>>
where
    S: AsyncRead + Unpin,
{
    let mut head = [0u8; 4];
    stream.read_exact(&mut head).await.context("request")?;
    let mut raw = head.to_vec();
    match head[3] {
        ATYP_IPV4 => {
            let mut rest = [0u8; 6];
            stream
                .read_exact(&mut rest)
                .await
                .context("address and port")?;
            raw.extend_from_slice(&rest);
        }
        ATYP_DOMAIN => {
            let mut len = [0u8; 1];
            stream.read_exact(&mut len).await.context("name length")?;
            raw.push(len[0]);
            let mut rest = vec![0u8; usize::from(len[0]) + 2];
            stream
                .read_exact(&mut rest)
                .await
                .context("name and port")?;
            raw.extend_from_slice(&rest);
        }
        ATYP_IPV6 => {
            let mut rest = [0u8; 18];
            stream
                .read_exact(&mut rest)
                .await
                .context("address and port")?;
            raw.extend_from_slice(&rest);
        }
        _ => {}
    }
    Ok(raw)
}

/// Writes the server reply.
pub async fn write_reply<S>(stream: &mut S, code: u8) -> Result<()>
where
    S: AsyncWrite + Unpin,
{
    stream
        .write_all(&encode_socks5_reply(code))
        .await
        .context("SOCKS5 reply")?;
    stream.flush().await.context("SOCKS5 reply")?;
    Ok(())
}

/// Writes the server reply with the bound address and port (the answer to `UDP ASSOCIATE`).
pub async fn write_reply_bound<S>(stream: &mut S, code: u8, bound: SocketAddrV4) -> Result<()>
where
    S: AsyncWrite + Unpin,
{
    stream
        .write_all(&encode_socks5_reply_bound(code, bound))
        .await
        .context("SOCKS5 reply")?;
    stream.flush().await.context("SOCKS5 reply")?;
    Ok(())
}

#[cfg(test)]
#[path = "login_tests.rs"]
mod login_tests;
#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
