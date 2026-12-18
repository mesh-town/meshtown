//! What the conditions of a filter are made of (split from `fence_sys` to keep it short): the platform's
//! structures for addresses, ports and programs, and the memory they point to.

#![cfg(windows)]

use std::ptr::null_mut;

use windows_sys::core::GUID;
use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform as wfp;

use super::fence_sys::{check, wide};
use crate::tunnel::service::fence::{Cond, Rule};

/// The conditions of a rule and what they point to; `None` when a block cannot name its program (logged). A
/// permit that cannot is an error: the protection would then be a fence with a hole in it.
pub(super) fn conditions(
    rule: &Rule,
    arena: &mut Arena,
) -> anyhow::Result<Option<Vec<wfp::FWPM_FILTER_CONDITION0>>> {
    let mut conds = Vec::new();
    for cond in &rule.conds {
        match condition(cond, arena) {
            Ok(done) => conds.push(done),
            Err(why) if !rule.permit => {
                tracing::warn!("a program stays unfenced: {why:#}");
                return Ok(None);
            }
            Err(why) => return Err(why),
        }
    }
    Ok(Some(conds))
}

/// What the conditions of one filter point to; it must live until the filter is added.
#[derive(Default)]
pub(super) struct Arena {
    // Boxed on purpose: a condition points into the box, which must not move when the vector grows.
    #[allow(clippy::vec_box)]
    v4: Vec<Box<wfp::FWP_V4_ADDR_AND_MASK>>,
    #[allow(clippy::vec_box)]
    v6: Vec<Box<wfp::FWP_V6_ADDR_AND_MASK>>,
    app_ids: Vec<AppId>,
}

/// The identity of a program for the platform, from its file; freed by the platform's own call.
struct AppId(*mut wfp::FWP_BYTE_BLOB);

impl AppId {
    fn of(path: &str) -> anyhow::Result<Self> {
        let name = wide(path);
        let mut blob: *mut wfp::FWP_BYTE_BLOB = null_mut();
        // SAFETY: `name` is NUL-terminated and outlives the call; the out pointer is valid.
        let code = unsafe { wfp::FwpmGetAppIdFromFileName0(name.as_ptr(), &mut blob) };
        check("FwpmGetAppIdFromFileName0", code).map_err(|e| anyhow::anyhow!("{path}: {e}"))?;
        Ok(Self(blob))
    }
}

impl Drop for AppId {
    fn drop(&mut self) {
        let mut blob = self.0.cast::<core::ffi::c_void>();
        // SAFETY: the blob was allocated by the platform in `of` and is freed once.
        unsafe { wfp::FwpmFreeMemory0(&mut blob) };
    }
}

fn value<T>(kind: wfp::FWP_DATA_TYPE, fill: T) -> wfp::FWP_CONDITION_VALUE0
where
    T: FnOnce() -> wfp::FWP_CONDITION_VALUE0_0,
{
    wfp::FWP_CONDITION_VALUE0 {
        r#type: kind,
        Anonymous: fill(),
    }
}

fn equal(field: GUID, to: wfp::FWP_CONDITION_VALUE0) -> wfp::FWPM_FILTER_CONDITION0 {
    wfp::FWPM_FILTER_CONDITION0 {
        fieldKey: field,
        matchType: wfp::FWP_MATCH_EQUAL,
        conditionValue: to,
    }
}

fn uint16(field: GUID, n: u16) -> wfp::FWPM_FILTER_CONDITION0 {
    equal(
        field,
        value(wfp::FWP_UINT16, || wfp::FWP_CONDITION_VALUE0_0 {
            uint16: n,
        }),
    )
}

fn condition(cond: &Cond, arena: &mut Arena) -> anyhow::Result<wfp::FWPM_FILTER_CONDITION0> {
    Ok(match cond {
        Cond::App(path) => app(path, arena)?,
        Cond::Remote(ip, len) => remote(*ip, *len, arena),
        Cond::RemotePort(port) => uint16(wfp::FWPM_CONDITION_IP_REMOTE_PORT, *port),
        Cond::LocalPort(port) => uint16(wfp::FWPM_CONDITION_IP_LOCAL_PORT, *port),
        Cond::Local(ip) => {
            let to = value(wfp::FWP_UINT32, || wfp::FWP_CONDITION_VALUE0_0 {
                uint32: u32::from(*ip),
            });
            equal(wfp::FWPM_CONDITION_IP_LOCAL_ADDRESS, to)
        }
        Cond::Udp => {
            let to = value(wfp::FWP_UINT8, || wfp::FWP_CONDITION_VALUE0_0 { uint8: 17 });
            equal(wfp::FWPM_CONDITION_IP_PROTOCOL, to)
        }
    })
}

fn app(path: &str, arena: &mut Arena) -> anyhow::Result<wfp::FWPM_FILTER_CONDITION0> {
    let id = AppId::of(path)?;
    let blob = id.0;
    arena.app_ids.push(id);
    let to = value(wfp::FWP_BYTE_BLOB_TYPE, || wfp::FWP_CONDITION_VALUE0_0 {
        byteBlob: blob,
    });
    Ok(equal(wfp::FWPM_CONDITION_ALE_APP_ID, to))
}

fn remote(ip: std::net::IpAddr, len: u8, arena: &mut Arena) -> wfp::FWPM_FILTER_CONDITION0 {
    let field = wfp::FWPM_CONDITION_IP_REMOTE_ADDRESS;
    match ip {
        std::net::IpAddr::V4(ip) => {
            let mask = u32::MAX.checked_shl(32 - u32::from(len)).unwrap_or(0);
            arena.v4.push(Box::new(wfp::FWP_V4_ADDR_AND_MASK {
                addr: u32::from(ip),
                mask,
            }));
            let at: *mut _ = arena.v4.last_mut().map_or(null_mut(), |b| &mut **b);
            equal(
                field,
                value(wfp::FWP_V4_ADDR_MASK, || wfp::FWP_CONDITION_VALUE0_0 {
                    v4AddrMask: at,
                }),
            )
        }
        std::net::IpAddr::V6(ip) => {
            arena.v6.push(Box::new(wfp::FWP_V6_ADDR_AND_MASK {
                addr: ip.octets(),
                prefixLength: len,
            }));
            let at: *mut _ = arena.v6.last_mut().map_or(null_mut(), |b| &mut **b);
            equal(
                field,
                value(wfp::FWP_V6_ADDR_MASK, || wfp::FWP_CONDITION_VALUE0_0 {
                    v6AddrMask: at,
                }),
            )
        }
    }
}
