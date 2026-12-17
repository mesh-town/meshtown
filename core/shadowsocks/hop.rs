//! The client side of SOCKS5: reach the target through the local proxy of the node.

use std::io;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::watch;

use crate::proxy::socks5::{
    encode_socks5_request, Target, ATYP_DOMAIN, ATYP_IPV4, ATYP_IPV6, METHOD_USER_PASS,
    OUTSIDE_LOGIN, OUTSIDE_MEMBER_LOGIN, REP_OK, VERSION,
};
use crate::proxy::ProxyFace;

const HOP_LIMIT: Duration = Duration::from_secs(10);

/// Connect to the target through SOCKS5 with the `outside` login, or `outside-member` for a key with town access.
pub(super) async fn connect(
    face: &watch::Receiver<ProxyFace>,
    target: &Target,
    port: u16,
    member: bool,
) -> Result<TcpStream, &'static str> {
    let addr = face.borrow().addr.ok_or("SOCKS5 proxy is off")?;
    let hop = async {
        let mut stream = TcpStream::connect(addr).await?;
        login(&mut stream, member).await?;
        request(&mut stream, target, port).await?;
        Ok::<_, io::Error>(stream)
    };
    match tokio::time::timeout(HOP_LIMIT, hop).await {
        Ok(Ok(stream)) => Ok(stream),
        _ => Err("SOCKS5 proxy refused the target"),
    }
}

async fn login(stream: &mut TcpStream, member: bool) -> io::Result<()> {
    let name = match member {
        true => OUTSIDE_MEMBER_LOGIN,
        false => OUTSIDE_LOGIN,
    };
    stream.write_all(&[VERSION, 1, METHOD_USER_PASS]).await?;
    let mut method = [0u8; 2];
    stream.read_exact(&mut method).await?;
    if method != [VERSION, METHOD_USER_PASS] {
        return Err(io::Error::other("method refused"));
    }
    let mut frame = vec![1, name.len() as u8];
    frame.extend_from_slice(name.as_bytes());
    frame.extend_from_slice(&[1, b'x']);
    stream.write_all(&frame).await?;
    let mut reply = [0u8; 2];
    stream.read_exact(&mut reply).await?;
    match reply[1] {
        0 => Ok(()),
        _ => Err(io::Error::other("login refused")),
    }
}

async fn request(stream: &mut TcpStream, target: &Target, port: u16) -> io::Result<()> {
    let frame = encode_socks5_request(target, port).map_err(io::Error::other)?;
    stream.write_all(&frame).await?;
    let mut head = [0u8; 4];
    stream.read_exact(&mut head).await?;
    if head[0] != VERSION || head[1] != REP_OK {
        return Err(io::Error::other("connect refused"));
    }
    skip_address(stream, head[3]).await
}

/// Read the bound address of the reply. It has any length.
async fn skip_address(stream: &mut TcpStream, atyp: u8) -> io::Result<()> {
    let len = match atyp {
        ATYP_IPV4 => 4,
        ATYP_IPV6 => 16,
        ATYP_DOMAIN => usize::from(stream.read_u8().await?),
        _ => return Err(io::Error::other("bad address type")),
    };
    let mut rest = vec![0u8; len + 2];
    stream.read_exact(&mut rest).await?;
    Ok(())
}
