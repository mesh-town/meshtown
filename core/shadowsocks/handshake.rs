//! The start of one connection: find the key, check time and salt, read the request header.
//! Every failure gives a short reason. The reason has no key and no bytes of the request.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;

use super::cipher::{SessionCipher, KEY_LEN, SALT_LEN, TAG_LEN};
use super::header::{parse_request_header, Request, FIXED_REQUEST_LEN};
use super::keyring::Keys;
use super::replay::{time_ok, SaltCache};
use super::trial::find_key;

/// The whole handshake must end in this time.
pub(super) const HANDSHAKE_LIMIT: Duration = Duration::from_secs(10);
const FIRST_READ: usize = SALT_LEN + FIXED_REQUEST_LEN + TAG_LEN;

/// A request that passed all checks.
pub(super) struct Accepted {
    pub index: usize,
    pub psk: [u8; KEY_LEN],
    pub salt: [u8; SALT_LEN],
    pub cipher: SessionCipher,
    pub request: Request,
}

pub(super) async fn accept(
    stream: &mut TcpStream,
    keys: &Keys,
    salts: &Mutex<SaltCache>,
    now: u64,
) -> Result<Accepted, &'static str> {
    let run = read_request(stream, keys, salts, now);
    match tokio::time::timeout(HANDSHAKE_LIMIT, run).await {
        Ok(result) => result,
        Err(_) => Err("handshake took too long"),
    }
}

async fn read_request(
    stream: &mut TcpStream,
    keys: &Keys,
    salts: &Mutex<SaltCache>,
    now: u64,
) -> Result<Accepted, &'static str> {
    // One read call only: the server must not show how many bytes it takes.
    let mut head = [0u8; FIRST_READ];
    let got = stream.read(&mut head).await.map_err(|_| "read failed")?;
    if got != FIRST_READ {
        return Err("first read is too short");
    }
    let salt: [u8; SALT_LEN] = head[..SALT_LEN].try_into().map_err(|_| "bad salt")?;
    let found = find_key(&keys.psks, &salt, &head[SALT_LEN..]);
    let (index, mut cipher, fixed) = found.ok_or("no key opens the request")?;
    if !time_ok(fixed.timestamp, now) {
        return Err("request time is out of the window");
    }
    if !lock(salts).insert(salt, now) {
        return Err("salt was used before");
    }
    let mut chunk = vec![0u8; usize::from(fixed.length) + TAG_LEN];
    stream
        .read_exact(&mut chunk)
        .await
        .map_err(|_| "header chunk is cut")?;
    cipher
        .open(&mut chunk)
        .map_err(|_| "header chunk is not valid")?;
    let request = parse_request_header(&chunk).map_err(|_| "request header is not valid")?;
    let psk = keys.psks[index];
    Ok(Accepted {
        index,
        psk,
        salt,
        cipher,
        request,
    })
}

fn lock(salts: &Mutex<SaltCache>) -> std::sync::MutexGuard<'_, SaltCache> {
    salts.lock().unwrap_or_else(PoisonError::into_inner)
}
