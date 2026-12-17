//! Request and response headers.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use ring::rand::{SecureRandom, SystemRandom};

use super::cipher::SALT_LEN;
use super::error::SsError;
use crate::proxy::socks5::{Target, ATYP_DOMAIN, ATYP_IPV4, ATYP_IPV6};

pub const TYPE_REQUEST: u8 = 0;
pub const TYPE_RESPONSE: u8 = 1;
pub const MAX_PADDING: usize = 900;
/// Plain size of the request fixed header.
pub const FIXED_REQUEST_LEN: usize = 1 + 8 + 2;
/// Plain size of the response fixed header.
pub const FIXED_RESPONSE_LEN: usize = 1 + 8 + SALT_LEN + 2;

/// Fixed header: type, time and the length of the next chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fixed {
    pub kind: u8,
    pub timestamp: u64,
    pub length: u16,
}

/// Variable request header: target, port and initial data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub target: Target,
    pub port: u16,
    pub payload: Vec<u8>,
}

pub fn encode_fixed_request(timestamp: u64, length: u16) -> [u8; FIXED_REQUEST_LEN] {
    let mut out = [0u8; FIXED_REQUEST_LEN];
    out[0] = TYPE_REQUEST;
    out[1..9].copy_from_slice(&timestamp.to_be_bytes());
    out[9..].copy_from_slice(&length.to_be_bytes());
    out
}

/// Parse a request fixed header. The type must be 0.
pub fn parse_fixed_request(plain: &[u8]) -> Result<Fixed, SsError> {
    if plain.len() != FIXED_REQUEST_LEN {
        return Err(SsError::Truncated);
    }
    if plain[0] != TYPE_REQUEST {
        return Err(SsError::WrongType);
    }
    Ok(read_fixed(plain, &plain[9..11]))
}

pub fn encode_fixed_response(
    timestamp: u64,
    request_salt: &[u8; SALT_LEN],
    length: u16,
) -> [u8; FIXED_RESPONSE_LEN] {
    let mut out = [0u8; FIXED_RESPONSE_LEN];
    out[0] = TYPE_RESPONSE;
    out[1..9].copy_from_slice(&timestamp.to_be_bytes());
    out[9..9 + SALT_LEN].copy_from_slice(request_salt);
    out[9 + SALT_LEN..].copy_from_slice(&length.to_be_bytes());
    out
}

/// Parse a response fixed header. The type must be 1 and the salt must match.
pub fn parse_fixed_response(plain: &[u8], request_salt: &[u8; SALT_LEN]) -> Result<Fixed, SsError> {
    if plain.len() != FIXED_RESPONSE_LEN {
        return Err(SsError::Truncated);
    }
    if plain[0] != TYPE_RESPONSE {
        return Err(SsError::WrongType);
    }
    if plain[9..9 + SALT_LEN] != request_salt[..] {
        return Err(SsError::SaltMismatch);
    }
    Ok(read_fixed(plain, &plain[9 + SALT_LEN..]))
}

fn read_fixed(plain: &[u8], length: &[u8]) -> Fixed {
    let mut time = [0u8; 8];
    time.copy_from_slice(&plain[1..9]);
    Fixed {
        kind: plain[0],
        timestamp: u64::from_be_bytes(time),
        length: u16::from_be_bytes([length[0], length[1]]),
    }
}

/// Build the variable request header with `padding` random bytes.
pub fn encode_request_header(
    target: &Target,
    port: u16,
    padding: usize,
    payload: &[u8],
) -> Result<Vec<u8>, SsError> {
    if padding > MAX_PADDING {
        return Err(SsError::PaddingTooLong);
    }
    if padding == 0 && payload.is_empty() {
        return Err(SsError::EmptyHeader);
    }
    let mut out = encode_address(target)?;
    out.extend_from_slice(&port.to_be_bytes());
    out.extend_from_slice(&(padding as u16).to_be_bytes());
    let start = out.len();
    out.resize(start + padding, 0);
    SystemRandom::new()
        .fill(&mut out[start..])
        .map_err(|_| SsError::Random)?;
    out.extend_from_slice(payload);
    Ok(out)
}

fn encode_address(target: &Target) -> Result<Vec<u8>, SsError> {
    match target {
        Target::Ip(IpAddr::V4(ip)) => Ok([&[ATYP_IPV4][..], &ip.octets()].concat()),
        Target::Ip(IpAddr::V6(ip)) => Ok([&[ATYP_IPV6][..], &ip.octets()].concat()),
        Target::Domain(name) => encode_name(name),
    }
}

fn encode_name(name: &str) -> Result<Vec<u8>, SsError> {
    let len = u8::try_from(name.len()).map_err(|_| SsError::BadAddress)?;
    Ok([&[ATYP_DOMAIN, len][..], name.as_bytes()].concat())
}

/// Parse the variable request header.
pub fn parse_request_header(plain: &[u8]) -> Result<Request, SsError> {
    let (target, rest) = parse_address(plain)?;
    let (port, rest) = take_u16(rest)?;
    let (padding, rest) = take_u16(rest)?;
    let padding = padding as usize;
    if padding > MAX_PADDING {
        return Err(SsError::PaddingTooLong);
    }
    if padding > rest.len() {
        return Err(SsError::PaddingPastChunk);
    }
    let payload = rest[padding..].to_vec();
    if padding == 0 && payload.is_empty() {
        return Err(SsError::EmptyHeader);
    }
    Ok(Request {
        target,
        port,
        payload,
    })
}

fn take(data: &[u8], count: usize) -> Result<(&[u8], &[u8]), SsError> {
    data.split_at_checked(count).ok_or(SsError::Truncated)
}

fn take_u16(data: &[u8]) -> Result<(u16, &[u8]), SsError> {
    let (head, rest) = take(data, 2)?;
    Ok((u16::from_be_bytes([head[0], head[1]]), rest))
}

fn parse_address(data: &[u8]) -> Result<(Target, &[u8]), SsError> {
    let (atyp, rest) = take(data, 1)?;
    match atyp[0] {
        ATYP_IPV4 => take_ip::<4>(rest),
        ATYP_IPV6 => take_ip::<16>(rest),
        ATYP_DOMAIN => take_name(rest),
        _ => Err(SsError::BadAddress),
    }
}

fn take_ip<const N: usize>(data: &[u8]) -> Result<(Target, &[u8]), SsError> {
    let (octets, rest) = take(data, N)?;
    let ip = match N {
        4 => IpAddr::V4(Ipv4Addr::new(octets[0], octets[1], octets[2], octets[3])),
        _ => IpAddr::V6(Ipv6Addr::from(
            <[u8; 16]>::try_from(octets).map_err(|_| SsError::BadAddress)?,
        )),
    };
    Ok((Target::Ip(ip), rest))
}

fn take_name(data: &[u8]) -> Result<(Target, &[u8]), SsError> {
    let (len, rest) = take(data, 1)?;
    let (name, rest) = take(rest, len[0] as usize)?;
    let name = std::str::from_utf8(name).map_err(|_| SsError::BadAddress)?;
    Ok((Target::Domain(name.to_string()), rest))
}

#[cfg(test)]
#[path = "header_tests.rs"]
mod tests;
