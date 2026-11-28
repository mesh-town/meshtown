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

/// `classify` when the system's primary interface is known too. A default route on a tunnel while the primary
/// service is a physical interface is our own hold tunnel (it leaves the primary service alone); the primary
/// interface is then the physical one. A foreign VPN on NetworkExtension is the primary service itself.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn classify_with(
    default_iface: Option<&str>,
    primary: Option<&str>,
) -> Result<String, GuardError> {
    match (default_iface, primary) {
        (Some(d), Some(p)) if is_tunnel_name(d) && !is_tunnel_name(p) => Ok(p.to_string()),
        _ => classify(default_iface),
    }
}

/// `classify` of the default route; on macOS a tunnel there is checked against the primary service.
#[cfg(target_os = "macos")]
async fn classify_now() -> Result<String, GuardError> {
    let default = netwatch::interfaces::default_route_interface().await;
    classify_route(default, || {
        super::service::mac::held::net::primary().map(|n| n.iface)
    })
    .await
}

/// The default route `default`: when it is a tunnel's, `primary` (blocking, run off the runtime) names the primary
/// interface; otherwise `primary` is not asked.
#[cfg(target_os = "macos")]
pub(crate) async fn classify_route(
    default: Option<String>,
    primary: impl FnOnce() -> Option<String> + Send + 'static,
) -> Result<String, GuardError> {
    if !default.as_deref().is_some_and(is_tunnel_name) {
        return classify(default.as_deref());
    }
    let primary = crate::node::output::spawn_blocking(primary)
        .await
        .ok()
        .flatten();
    classify_with(default.as_deref(), primary.as_deref())
}

#[cfg(all(not(windows), not(target_os = "macos")))]
async fn classify_now() -> Result<String, GuardError> {
    classify(
        netwatch::interfaces::default_route_interface()
            .await
            .as_deref(),
    )
}

/// The physical interface of the default route now (before our own tunnel exists).
pub(crate) async fn physical_iface() -> Result<String, GuardError> {
    #[cfg(windows)]
    return super::win_route::physical_alias();
    #[cfg(not(windows))]
    classify_now().await
}

/// The physical interface after our tunnel took the default route: the new answer when it is not a tunnel's,
/// otherwise the previous one.
pub(crate) async fn refreshed_iface(previous: &str) -> String {
    #[cfg(windows)]
    let now = super::win_route::physical_alias();
    #[cfg(not(windows))]
    let now = classify_now().await;
    now.unwrap_or_else(|_| previous.to_string())
}
