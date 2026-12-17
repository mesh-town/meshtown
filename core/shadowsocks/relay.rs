//! Two copy loops between the phone (encrypted chunks) and the SOCKS5 hop (plain bytes).

use std::io;

use ring::rand::{SecureRandom, SystemRandom};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;

use super::chunk::{open_length, open_payload, seal_chunk, MAX_CHUNK_DATA, SEALED_LEN_SIZE};
use super::cipher::{session_key, SessionCipher, KEY_LEN, SALT_LEN, TAG_LEN};
use super::handshake::Accepted;
use super::header::encode_fixed_response;

/// What the response needs: the key, the request salt and the clock.
pub(super) struct Reply {
    pub psk: [u8; KEY_LEN],
    pub request_salt: [u8; SALT_LEN],
    pub now: u64,
}

/// Run both directions. One side that ends closes the write side of the other.
pub(super) async fn run(
    client: TcpStream,
    hop: TcpStream,
    accepted: Accepted,
    now: u64,
) -> io::Result<()> {
    let (client_rd, client_wr) = client.into_split();
    let (hop_rd, hop_wr) = hop.into_split();
    let reply = Reply {
        psk: accepted.psk,
        request_salt: accepted.salt,
        now,
    };
    let up = to_target(client_rd, hop_wr, accepted);
    let down = to_client(hop_rd, client_wr, reply);
    tokio::try_join!(up, down).map(|_| ())
}

async fn to_target(
    mut rd: OwnedReadHalf,
    mut wr: OwnedWriteHalf,
    mut acc: Accepted,
) -> io::Result<()> {
    if !acc.request.payload.is_empty() {
        wr.write_all(&acc.request.payload).await?;
    }
    while let Some(data) = read_chunk(&mut rd, &mut acc.cipher).await? {
        wr.write_all(&data).await?;
    }
    wr.shutdown().await
}

/// The next chunk of the phone. `None` at a clean end of the stream.
async fn read_chunk(
    rd: &mut OwnedReadHalf,
    cipher: &mut SessionCipher,
) -> io::Result<Option<Vec<u8>>> {
    let mut sealed_len = [0u8; SEALED_LEN_SIZE];
    match rd.read_exact(&mut sealed_len).await {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = open_length(cipher, &sealed_len).map_err(io::Error::other)?;
    let mut sealed = vec![0u8; len + TAG_LEN];
    rd.read_exact(&mut sealed).await?;
    open_payload(cipher, &sealed)
        .map(Some)
        .map_err(io::Error::other)
}

async fn to_client(mut rd: OwnedReadHalf, mut wr: OwnedWriteHalf, reply: Reply) -> io::Result<()> {
    let mut buf = vec![0u8; MAX_CHUNK_DATA];
    let got = rd.read(&mut buf).await?;
    let (first, mut cipher) = first_write(&reply, &buf[..got])?;
    wr.write_all(&first).await?;
    loop {
        let got = rd.read(&mut buf).await?;
        if got == 0 {
            return wr.shutdown().await;
        }
        let sealed = seal_chunk(&mut cipher, &buf[..got]).map_err(io::Error::other)?;
        wr.write_all(&sealed).await?;
    }
}

/// Salt, fixed header and first chunk in one buffer: the server must send them in one write.
fn first_write(reply: &Reply, data: &[u8]) -> io::Result<(Vec<u8>, SessionCipher)> {
    let mut salt = [0u8; SALT_LEN];
    SystemRandom::new()
        .fill(&mut salt)
        .map_err(|_| io::Error::other("random source failed"))?;
    let mut cipher = SessionCipher::new(&session_key(&reply.psk, &salt));
    let mut fixed =
        encode_fixed_response(reply.now, &reply.request_salt, data.len() as u16).to_vec();
    cipher.seal(&mut fixed);
    let mut payload = data.to_vec();
    cipher.seal(&mut payload);
    Ok(([&salt[..], &fixed, &payload].concat(), cipher))
}
