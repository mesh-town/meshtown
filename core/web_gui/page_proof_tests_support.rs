//! The proof reply of a stand-in node in the tests. All stand-in nodes use these functions.

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::{proof, PROOF_PATH};

/// The reply to `request` if it asks for the proof; `None` for other requests.
pub(crate) fn proof_reply(request: &[u8], token: &str, port: u16) -> Option<String> {
    let text = String::from_utf8_lossy(request);
    let query = text.strip_prefix("GET ")?.strip_prefix(PROOF_PATH)?;
    let nonce = query.strip_prefix("?nonce=")?.split(' ').next()?;
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let body = format!(r#"{{"proof":"{}"}}"#, proof(token, address, nonce));
    Some(format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    ))
}

/// Reads the next bytes of `stream`. It first answers the proof request, if the client sends one.
#[cfg_attr(not(feature = "gui"), allow(dead_code))]
pub(crate) async fn read_past_proof(stream: &mut TcpStream, token: &str) -> Vec<u8> {
    let port = stream.local_addr().map_or(0, |a| a.port());
    let mut buf = [0u8; 4096];
    loop {
        let n = stream.read(&mut buf).await.unwrap_or(0);
        let Some(reply) = proof_reply(&buf[..n], token, port) else {
            return buf[..n].to_vec();
        };
        let _ = stream.write_all(reply.as_bytes()).await;
    }
}
