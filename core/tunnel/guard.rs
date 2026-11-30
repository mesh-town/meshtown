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
                    "another VPN ({name}) already carries your internet traffic"
                )
            }
            GuardError::NoRoute => write!(f, "there is no internet connection"),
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

/// `classify` when the system's primary interface and the device of our own hold tunnel (`own`) are known too.
/// A default route on a tunnel that is our hold tunnel's device, while the primary service is a physical
/// interface (the hold tunnel leaves the primary service alone), is ours; the primary interface is then the
/// physical one. Any other tunnel, a foreign VPN included, is refused.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn classify_with(
    default_iface: Option<&str>,
    primary: Option<&str>,
    own: Option<&str>,
) -> Result<String, GuardError> {
    match (default_iface, primary) {
        (Some(d), Some(p)) if is_tunnel_name(d) && !is_tunnel_name(p) && own == Some(d) => {
            Ok(p.to_string())
        }
        _ => classify(default_iface),
    }
}

/// `classify` of the default route; on macOS a tunnel there is checked against the primary service.
#[cfg(target_os = "macos")]
async fn classify_now() -> Result<String, GuardError> {
    let default = netwatch::interfaces::default_route_interface().await;
    let dir = std::path::PathBuf::from(super::service::proto::DATA);
    classify_route(default, reads(dir)).await
}

/// What a tunnel route is checked against: the primary interface and the hold tunnel's device recorded in `dir`.
#[cfg(target_os = "macos")]
pub(crate) fn reads(
    dir: std::path::PathBuf,
) -> impl FnOnce() -> (Option<String>, Option<String>) + Send + 'static {
    move || {
        (
            super::service::mac::held::net::primary().map(|n| n.iface),
            read_mark(&dir.join(super::service::proto::HOLD_TUN_FILE)),
        )
    }
}

/// The device of the hold tunnel as the service recorded it; none if there is no record.
#[cfg(target_os = "macos")]
fn read_mark(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let name = text.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// The default route `default`: when it is a tunnel's, `read` (blocking, run off the runtime) names the primary
/// interface and the hold tunnel's device; otherwise `read` is not called.
#[cfg(target_os = "macos")]
pub(crate) async fn classify_route(
    default: Option<String>,
    read: impl FnOnce() -> (Option<String>, Option<String>) + Send + 'static,
) -> Result<String, GuardError> {
    route_checked(default, read, false).await
}

/// `classify_route` once our own main tunnel is up: a tunnel device on the default route is taken as ours
/// (the main tunnel or the node itself put it there), so only the primary interface from `read` matters; a
/// tunnel or nothing as primary is refused as before.
#[cfg(target_os = "macos")]
pub(crate) async fn refreshed_route(
    default: Option<String>,
    read: impl FnOnce() -> (Option<String>, Option<String>) + Send + 'static,
) -> Result<String, GuardError> {
    route_checked(default, read, true).await
}

/// Shared body: a tunnel default route is checked against `read`; `own_default` makes that device count as ours
/// instead of the recorded hold tunnel's.
#[cfg(target_os = "macos")]
async fn route_checked(
    default: Option<String>,
    read: impl FnOnce() -> (Option<String>, Option<String>) + Send + 'static,
    own_default: bool,
) -> Result<String, GuardError> {
    if !default.as_deref().is_some_and(is_tunnel_name) {
        return classify(default.as_deref());
    }
    let (primary, mark) = crate::node::output::spawn_blocking(read)
        .await
        .unwrap_or_default();
    let own = if own_default { default.clone() } else { mark };
    classify_with(default.as_deref(), primary.as_deref(), own.as_deref())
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
    #[cfg(target_os = "macos")]
    let now = {
        let default = netwatch::interfaces::default_route_interface().await;
        let dir = std::path::PathBuf::from(super::service::proto::DATA);
        refreshed_route(default, reads(dir)).await
    };
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let now = classify_now().await;
    now.unwrap_or_else(|_| previous.to_string())
}
