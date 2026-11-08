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
    /// The `tunnel` block of `/api/state`: `state` is `off`, `starting`, `on`, `error` or `needs_repair`; `iface`
    /// is the physical interface while on, `error` the reason after a failure; the other key is `null`.
    pub(crate) fn block(&self) -> serde_json::Value {
        let (state, iface, error) = match self {
            TunnelStatus::Off => ("off", None, None),
            TunnelStatus::Starting => ("starting", None, None),
            TunnelStatus::On { iface } => ("on", Some(iface.as_str()), None),
            TunnelStatus::Error(why) => ("error", None, Some(why.as_str())),
            TunnelStatus::NeedsRepair => ("needs_repair", None, None),
        };
        serde_json::json!({"state": state, "iface": iface, "error": error})
    }
}
