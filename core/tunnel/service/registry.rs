//! The list of the users of the service in the registry: `Users` (`REG_MULTI_SZ`) under the service's
//! `Parameters` key, which only administrators can write to.

#![cfg(windows)]

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_MULTI_SZ, REG_OPTION_NON_VOLATILE,
};

const PARAMETERS: &str = r"SYSTEM\CurrentControlSet\Services\MeshTownTunnel\Parameters";
const USERS: &str = "Users";

fn wide(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain([0]).collect()
}

/// The names in a `REG_MULTI_SZ` value (the data is the whole value, in UTF-16 units).
fn parse_multi(units: &[u16]) -> Vec<String> {
    let names = units.split(|u| *u == 0).filter(|n| !n.is_empty());
    names
        .map(|n| OsString::from_wide(n).to_string_lossy().into_owned())
        .collect()
}

fn encode_multi(names: &[String]) -> Vec<u16> {
    let mut units: Vec<u16> = names.iter().flat_map(|n| wide(n)).collect();
    units.push(0);
    units
}

/// An open registry key, closed on drop.
struct Key(HKEY);

impl Key {
    fn open(access: u32) -> Option<Self> {
        let mut key: HKEY = std::ptr::null_mut();
        // SAFETY: a valid root key and a NUL-terminated name; `key` is a valid out pointer.
        let code = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                wide(PARAMETERS).as_ptr(),
                0,
                access,
                &mut key,
            )
        };
        (code == ERROR_SUCCESS).then_some(Self(key))
    }

    fn create() -> anyhow::Result<Self> {
        let mut key: HKEY = std::ptr::null_mut();
        // SAFETY: as in `open`; the class, the attributes and the disposition are optional and null.
        let code = unsafe {
            RegCreateKeyExW(
                HKEY_LOCAL_MACHINE,
                wide(PARAMETERS).as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                std::ptr::null(),
                &mut key,
                std::ptr::null_mut(),
            )
        };
        anyhow::ensure!(
            code == ERROR_SUCCESS,
            "cannot open the service settings (code {code})"
        );
        Ok(Self(key))
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by `open` or `create` and is closed once.
        unsafe { RegCloseKey(self.0) };
    }
}

/// The SIDs recorded for the service; none when the value is not there or cannot be read.
pub(crate) fn read_users() -> Vec<String> {
    let Some(key) = Key::open(KEY_READ) else {
        return Vec::new();
    };
    let name = wide(USERS);
    let (mut kind, mut bytes) = (0u32, 0u32);
    // SAFETY: the first call only asks for the size of the value.
    let asked = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            std::ptr::null(),
            &mut kind,
            std::ptr::null_mut(),
            &mut bytes,
        )
    };
    if asked != ERROR_SUCCESS || kind != REG_MULTI_SZ {
        return Vec::new();
    }
    let mut units = vec![0u16; (bytes as usize).div_ceil(2)];
    let room = (units.len() * 2) as u32;
    bytes = room;
    // SAFETY: `units` has `bytes` bytes of room, and `key` is open for reading.
    let got = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            std::ptr::null(),
            &mut kind,
            units.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if got != ERROR_SUCCESS {
        return Vec::new();
    }
    units.truncate(bytes as usize / 2);
    parse_multi(&units)
}

pub(crate) fn write_users(users: &[String]) -> anyhow::Result<()> {
    let key = Key::create()?;
    let data = encode_multi(users);
    // SAFETY: `data` is valid for `data.len() * 2` bytes; `key` is open for writing.
    let code = unsafe {
        RegSetValueExW(
            key.0,
            wide(USERS).as_ptr(),
            0,
            REG_MULTI_SZ,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        )
    };
    anyhow::ensure!(
        code == ERROR_SUCCESS,
        "cannot write the users of the service (code {code})"
    );
    Ok(())
}
