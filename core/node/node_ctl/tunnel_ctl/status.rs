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
