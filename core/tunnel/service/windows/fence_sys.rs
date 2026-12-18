//! The protection in the system: filters of the Windows Filtering Platform. They live in a dynamic session, so
//! the system removes them when the engine handle is closed or the service dies. The filters sit in a sublayer
//! of ours with the greatest weight, on the layers that decide outgoing connections.

#![cfg(windows)]

use std::ptr::{null, null_mut};

use windows_sys::core::GUID;

use super::fence_cond::{conditions, Arena};
use crate::tunnel::service::fence::Rule;
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform as wfp;
use windows_sys::Win32::System::Rpc::RPC_C_AUTHN_WINNT;

/// The sublayer of the protection.
const SUBLAYER: GUID = GUID::from_u128(0x6f1d5b0e_7c1a_4a56_9d57_3b1f2d0c8a41);
const NAME: &str = "Mesh Town VPN apps";

pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// A system call that returns `0` when it worked and a code (the `HRESULT` of the platform) when not.
pub(super) fn check(call: &str, code: u32) -> anyhow::Result<()> {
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

    /// The filters of a rule, one per layer it works on: none when a block cannot name its program (logged).
    /// Any refusal of the platform is an error, and the transaction is rolled back.
    fn add_rule(&self, rule: &Rule) -> anyhow::Result<Vec<u64>> {
        let mut arena = Arena::default();
        let Some(mut conds) = conditions(rule, &mut arena)? else {
            return Ok(Vec::new());
        };
        let (v4, v6) = rule.families();
        let layers = [
            (v4, wfp::FWPM_LAYER_ALE_AUTH_CONNECT_V4),
            (v6, wfp::FWPM_LAYER_ALE_AUTH_CONNECT_V6),
        ];
        let mut ids = Vec::new();
        for (_, layer) in layers.iter().filter(|(on, _)| *on) {
            ids.push(self.add_filter(rule, &mut conds, *layer)?);
        }
        Ok(ids)
    }

    /// One filter on `layer`; what `conds` point to must outlive the call.
    fn add_filter(
        &self,
        rule: &Rule,
        conds: &mut [wfp::FWPM_FILTER_CONDITION0],
        layer: GUID,
    ) -> anyhow::Result<u64> {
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
        // SAFETY: the engine is open; the filter, its conditions, `name` and what the conditions point to (the
        // caller's arena) outlive the call; no security descriptor.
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
