//! The `shadowsocks.json` key file next to `web-token`: one pre-shared key (PSK) per phone.
//! The PSK is 16 bytes, for the method `2022-blake3-aes-128-gcm`. The key never goes to the log.

use std::fmt;
use std::io::{self, Read};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use ring::rand::{SecureRandom, SystemRandom};
use serde::Deserialize;

use crate::config::config_file::write_tmp_and_rename;

pub const KEYS_FILE_NAME: &str = "shadowsocks.json";
/// Length of one PSK in bytes.
pub const PSK_LEN: usize = 16;
/// The most keys one file holds.
pub const MAX_KEYS: usize = 64;
const MAX_FILE_BYTES: u64 = 64 * 1024;
const MAX_NAME_CHARS: usize = 32;
const FORMAT_VERSION: u64 = 1;

/// One change of the file at a time: a change reads the list, edits it and writes it back.
static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// One phone key.
#[derive(Clone, PartialEq, Eq)]
pub struct SsKey {
    pub name: String,
    pub psk: [u8; PSK_LEN],
    /// Unix time in seconds.
    pub created_at: u64,
    /// Whether the phone has the rights of a member node in the town.
    pub member: bool,
}

impl fmt::Debug for SsKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SsKey")
            .field("name", &self.name)
            .field("psk", &"<hidden>")
            .field("created_at", &self.created_at)
            .field("member", &self.member)
            .finish()
    }
}

#[derive(Deserialize)]
struct OnDisk {
    version: u64,
    keys: Vec<OnDiskKey>,
}

#[derive(Deserialize)]
struct OnDiskKey {
    name: String,
    psk: String,
    created_at: u64,
    #[serde(default)]
    member: bool,
}

fn into_key(d: OnDiskKey) -> Result<SsKey, String> {
    let bytes = data_encoding::BASE64
        .decode(d.psk.as_bytes())
        .map_err(|_| format!("the key \"{}\" is not base64", d.name))?;
    let psk: [u8; PSK_LEN] = bytes
        .try_into()
        .map_err(|_| format!("the key \"{}\" is not {PSK_LEN} bytes long", d.name))?;
    Ok(SsKey {
        name: d.name,
        psk,
        created_at: d.created_at,
        member: d.member,
    })
}

fn parse(text: &str) -> Result<Vec<SsKey>, String> {
    // The text of a `serde` error can quote the file, so only its position goes on.
    let d: OnDisk = serde_json::from_str(text).map_err(|e| {
        let (line, column) = (e.line(), e.column());
        format!("not JSON of the expected format (line {line}, column {column})")
    })?;
    if d.version != FORMAT_VERSION {
        return Err(format!("format version {} is not supported", d.version));
    }
    if d.keys.len() > MAX_KEYS {
        return Err(format!("more than {MAX_KEYS} keys"));
    }
    let keys = d
        .keys
        .into_iter()
        .map(into_key)
        .collect::<Result<Vec<_>, _>>()?;
    for (i, key) in keys.iter().enumerate() {
        if keys[..i].iter().any(|k| k.name == key.name) {
            return Err(format!("the name \"{}\" is used twice", key.name));
        }
    }
    Ok(keys)
}

/// Reads all keys. No file gives an empty list.
pub fn read_keys(dir: &Path) -> Result<Vec<SsKey>, String> {
    let path = dir.join(KEYS_FILE_NAME);
    let file = match std::fs::File::open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{KEYS_FILE_NAME}: read error: {e}")),
    };
    let mut text = String::new();
    let mut reader = file.take(MAX_FILE_BYTES + 1);
    reader
        .read_to_string(&mut text)
        .map_err(|e| format!("{KEYS_FILE_NAME}: read error: {e}"))?;
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(format!("{KEYS_FILE_NAME} is larger than 64 KiB"));
    }
    parse(&text).map_err(|why| format!("{KEYS_FILE_NAME}: {why}"))
}

fn write_keys(dir: &Path, keys: &[SsKey]) -> Result<(), String> {
    let b64 = |b: &[u8]| data_encoding::BASE64.encode(b);
    let list: Vec<_> = keys
        .iter()
        .map(|k| {
            serde_json::json!({
                "name": k.name,
                "psk": b64(&k.psk),
                "created_at": k.created_at,
                "member": k.member,
            })
        })
        .collect();
    let json = serde_json::json!({ "version": FORMAT_VERSION, "keys": list });
    let tmp = dir.join(format!(".{KEYS_FILE_NAME}.tmp-{}", std::process::id()));
    let result = write_tmp_and_rename(&tmp, &dir.join(KEYS_FILE_NAME), &format!("{json}\n"));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result.map_err(|e| format!("{KEYS_FILE_NAME}: write error: {e}"))
}

fn check_name(name: &str) -> Result<(), String> {
    let chars = name.chars().count();
    if chars == 0 || chars > MAX_NAME_CHARS {
        return Err(format!(
            "the name must have 1 to {MAX_NAME_CHARS} characters"
        ));
    }
    if name.chars().any(char::is_control) {
        return Err("the name must not have control characters".to_string());
    }
    Ok(())
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Adds a key with a random PSK and saves the file. Returns the new key.
pub fn add_key(dir: &Path, name: &str) -> Result<SsKey, String> {
    check_name(name)?;
    let _lock = WRITE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut keys = read_keys(dir)?;
    if keys.iter().any(|k| k.name == name) {
        return Err(format!("the name \"{name}\" is already used"));
    }
    if keys.len() >= MAX_KEYS {
        return Err(format!("the limit of {MAX_KEYS} keys is reached"));
    }
    let mut psk = [0u8; PSK_LEN];
    SystemRandom::new()
        .fill(&mut psk)
        .map_err(|_| "no random bytes from the system".to_string())?;
    let key = SsKey {
        name: name.to_string(),
        psk,
        created_at: unix_now(),
        member: false,
    };
    keys.push(key.clone());
    write_keys(dir, &keys)?;
    Ok(key)
}

/// Removes the key with this name. Returns `false` when there is no such key.
pub fn remove_key(dir: &Path, name: &str) -> Result<bool, String> {
    let _lock = WRITE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut keys = read_keys(dir)?;
    let before = keys.len();
    keys.retain(|k| k.name != name);
    if keys.len() == before {
        return Ok(false);
    }
    write_keys(dir, &keys)?;
    Ok(true)
}

/// Sets the town access of the key with this name. Returns `false` when there is no such key.
pub fn set_member(dir: &Path, name: &str, on: bool) -> Result<bool, String> {
    let _lock = WRITE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut keys = read_keys(dir)?;
    let Some(key) = keys.iter_mut().find(|k| k.name == name) else {
        return Ok(false);
    };
    key.member = on;
    write_keys(dir, &keys)?;
    Ok(true)
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
