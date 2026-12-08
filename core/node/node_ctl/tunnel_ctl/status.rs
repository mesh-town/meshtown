//! What the node says about the tunnel.

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TunnelStatus {
    Off,
    Starting,
    /// Up; `iface` is the physical interface the node's own traffic leaves through.
    On {
        iface: String,
    },
    Error(String),
    /// A helper died and left its changes (the DNS) in place.
    NeedsRepair,
}

impl TunnelStatus {
    /// The `tunnel` block the page reads: `enabled` is the wish (`tunnel.enabled`); `status` is `off`, `starting`,
    /// `on`, `error` or `needs_repair`; `iface` is the physical interface while on, `error` the reason after a
    /// failure; the other key is `null`.
    pub(crate) fn block(&self, enabled: bool) -> serde_json::Value {
        self.block_with(enabled, None)
    }

    /// `block` with `hold_error`: why the service refused the apps list or strictness, or `null`.
    pub(crate) fn block_with(&self, enabled: bool, hold_error: Option<&str>) -> serde_json::Value {
        let (state, iface, error) = match self {
            TunnelStatus::Off => ("off", None, None),
            TunnelStatus::Starting => ("starting", None, None),
            TunnelStatus::On { iface } => ("on", Some(iface.as_str()), None),
            TunnelStatus::Error(why) => ("error", None, Some(why.as_str())),
            TunnelStatus::NeedsRepair => ("needs_repair", None, None),
        };
        serde_json::json!({"enabled": enabled, "status": state, "iface": iface, "error": error,
            "hold_error": hold_error})
    }
}
