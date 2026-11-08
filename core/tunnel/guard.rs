//! The check before the tunnel comes up: another tunnel (a VPN) already owns the default route, and the physical
//! interface the node's own traffic leaves through.

/// Name prefixes of tunnel interfaces.
const TUNNEL_PREFIXES: [&str; 4] = ["utun", "wg", "tun", "tap"];

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum GuardError {
    /// The default route leaves through a tunnel that is not ours.
    OtherTunnel(String),
    /// There is no default route: nowhere to send the tunnel's traffic.
    NoRoute,
}

impl std::fmt::Display for GuardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GuardError::OtherTunnel(name) => {
                write!(
                    f,
                    "another tunnel ({name}) already carries the default route"
                )
            }
            GuardError::NoRoute => write!(f, "there is no default route"),
        }
    }
}

impl std::error::Error for GuardError {}

/// Whether the interface name is a tunnel's.
pub(crate) fn is_tunnel_name(name: &str) -> bool {
    TUNNEL_PREFIXES.iter().any(|p| name.starts_with(p))
}

/// The physical interface of a default route, or why there is none.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn classify(default_iface: Option<&str>) -> Result<String, GuardError> {
    match default_iface {
        None => Err(GuardError::NoRoute),
        Some(name) if is_tunnel_name(name) => Err(GuardError::OtherTunnel(name.to_string())),
        Some(name) => Ok(name.to_string()),
    }
}

/// The physical interface of the default route now (before our own tunnel exists).
pub(crate) async fn physical_iface() -> Result<String, GuardError> {
    #[cfg(windows)]
    return super::win_route::physical_alias();
    #[cfg(not(windows))]
    classify(
        netwatch::interfaces::default_route_interface()
            .await
            .as_deref(),
    )
}

/// The physical interface after our tunnel took the default route: the new answer when it is not a tunnel's,
/// otherwise the previous one.
pub(crate) async fn refreshed_iface(previous: &str) -> String {
    #[cfg(windows)]
    let now = super::win_route::physical_alias();
    #[cfg(not(windows))]
    let now = classify(
        netwatch::interfaces::default_route_interface()
            .await
            .as_deref(),
    );
    now.unwrap_or_else(|_| previous.to_string())
}
