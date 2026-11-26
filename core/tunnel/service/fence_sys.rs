//! The protection in the system: filters of the Windows Filtering Platform. They live in a dynamic session, so
//! the system removes them when the engine handle is closed or the service dies. The filters sit in a sublayer
//! of ours with the greatest weight, on the layers that decide outgoing connections.

#![cfg(windows)]

use std::ptr::{null, null_mut};

use windows_sys::core::GUID;

use super::fence::{Cond, Rule};
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform as wfp;
use windows_sys::Win32::System::Rpc::RPC_C_AUTHN_WINNT;

/// The sublayer of the protection.
const SUBLAYER: GUID = GUID::from_u128(0x6f1d5b0e_7c1a_4a56_9d57_3b1f2d0c8a41);
const NAME: &str = "Mesh Town VPN apps";

/// How the record is written when the scanner finds a program.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// A system call that returns `0` when it worked and a code (the `HRESULT` of the platform) when not.
fn check(call: &str, code: u32) -> anyhow::Result<()> {
    anyhow::ensure!(code == ERROR_SUCCESS, "{call} failed with {code:#010x}");
    Ok(())
}

/// The engine handle; closing it removes the filters of the dynamic session.
pub(super) struct Engine(HANDLE);

// SAFETY: the handle of the engine may be used from any thread; calls on it are serialised by the system.
unsafe impl Send for Engine {}

impl Drop for Engine {
    fn drop(&mut self) {
        // SAFETY: the handle was opened in `open` and is closed once.
        unsafe { wfp::FwpmEngineClose0(self.0) };
    }
}

impl Engine {
    pub(super) fn open() -> anyhow::Result<Self> {
        let mut name = wide(NAME);
        let session = wfp::FWPM_SESSION0 {
            displayData: display(&mut name),
            flags: wfp::FWPM_SESSION_FLAG_DYNAMIC,
            ..Default::default()
        };
        let mut handle: HANDLE = null_mut();
        // SAFETY: the session and `name` outlive the call; the out pointer is valid; no server, no identity.
        let code = unsafe {
            wfp::FwpmEngineOpen0(null(), RPC_C_AUTHN_WINNT, null(), &session, &mut handle)
        };
        check("FwpmEngineOpen0", code)?;
        let engine = Self(handle);
        engine.add_sublayer()?;
        Ok(engine)
    }

    fn add_sublayer(&self) -> anyhow::Result<()> {
        let mut name = wide(NAME);
        let sublayer = wfp::FWPM_SUBLAYER0 {
            subLayerKey: SUBLAYER,
            displayData: display(&mut name),
            weight: u16::MAX,
            ..Default::default()
        };
        // SAFETY: the engine is open; the sublayer and `name` outlive the call; no security descriptor.
        let code = unsafe { wfp::FwpmSubLayerAdd0(self.0, &sublayer, null_mut()) };
        check("FwpmSubLayerAdd0", code)
    }

    /// In one transaction: deletes the filters `old`, adds one per rule and layer; the ids of the new ones.
    pub(super) fn replace(&self, old: &[u64], new: &[Rule]) -> anyhow::Result<Vec<u64>> {
        // SAFETY: the engine is open.
        check("FwpmTransactionBegin0", unsafe {
            wfp::FwpmTransactionBegin0(self.0, 0)
        })?;
        let done = self.swap(old, new).and_then(|ids| {
            // SAFETY: the engine is open and a transaction is begun.
            check("FwpmTransactionCommit0", unsafe {
                wfp::FwpmTransactionCommit0(self.0)
            })?;
            Ok(ids)
        });
        if done.is_err() {
            // SAFETY: the engine is open; a failed commit leaves nothing to abort, which is not an error here.
            unsafe { wfp::FwpmTransactionAbort0(self.0) };
        }
        done
    }

    fn swap(&self, old: &[u64], new: &[Rule]) -> anyhow::Result<Vec<u64>> {
        for id in old {
            // SAFETY: the engine is open and a transaction is begun.
            check("FwpmFilterDeleteById0", unsafe {
                wfp::FwpmFilterDeleteById0(self.0, *id)
            })?;
        }
        let mut ids = Vec::new();
        for rule in new {
            ids.extend(self.add_rule(rule)?);
        }
        Ok(ids)
    }

    /// The filters of a rule: none when a block cannot name its program (logged), an error for a permit.
    fn add_rule(&self, rule: &Rule) -> anyhow::Result<Vec<u64>> {
        let (v4, v6) = rule.families();
        let layers = [
            (v4, wfp::FWPM_LAYER_ALE_AUTH_CONNECT_V4),
            (v6, wfp::FWPM_LAYER_ALE_AUTH_CONNECT_V6),
        ];
        let mut ids = Vec::new();
        for (_, layer) in layers.iter().filter(|(on, _)| *on) {
            match self.add_filter(rule, *layer) {
                Ok(id) => ids.push(id),
                Err(why) if !rule.permit => {
                    tracing::warn!("a program stays unfenced: {why:#}");
                    return Ok(Vec::new());
                }
                Err(why) => return Err(why),
            }
        }
        Ok(ids)
    }

    fn add_filter(&self, rule: &Rule, layer: GUID) -> anyhow::Result<u64> {
        let mut arena = Arena::default();
        let mut conds = Vec::new();
        for cond in &rule.conds {
            conds.push(condition(cond, &mut arena)?);
        }
        let mut name = wide(NAME);
        let kind = if rule.permit {
            wfp::FWP_ACTION_PERMIT
        } else {
            wfp::FWP_ACTION_BLOCK
        };
        let filter = wfp::FWPM_FILTER0 {
            displayData: display(&mut name),
            layerKey: layer,
            subLayerKey: SUBLAYER,
            weight: wfp::FWP_VALUE0 {
                r#type: wfp::FWP_UINT8,
                Anonymous: wfp::FWP_VALUE0_0 { uint8: rule.weight },
            },
            numFilterConditions: conds.len() as u32,
            filterCondition: if conds.is_empty() {
                null_mut()
            } else {
                conds.as_mut_ptr()
            },
            action: wfp::FWPM_ACTION0 {
                r#type: kind,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut id = 0u64;
        // SAFETY: the engine is open; the filter, its conditions, `name` and what the conditions point to (kept
        // in `arena`) outlive the call; no security descriptor.
        let code = unsafe { wfp::FwpmFilterAdd0(self.0, &filter, null_mut(), &mut id) };
        check("FwpmFilterAdd0", code)?;
        Ok(id)
    }
}

fn display(name: &mut [u16]) -> wfp::FWPM_DISPLAY_DATA0 {
    wfp::FWPM_DISPLAY_DATA0 {
        name: name.as_mut_ptr(),
        description: null_mut(),
    }
}

/// What the conditions of one filter point to; it must live until the filter is added.
#[derive(Default)]
struct Arena {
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
