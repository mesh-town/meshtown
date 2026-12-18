//! Binding outgoing sockets to a named network interface.
//!
//! The facade hides the per-OS mechanism: `SO_BINDTODEVICE` on Linux and Android,
//! `IP_BOUND_IF` on macOS, `IP_UNICAST_IF` on Windows. Other systems report
//! `Unsupported`, which callers treat as a refusal rather than a fallback to the default route.
//!
//! - `os` — the per-OS binding code, from `os_linux.rs`, `os_macos.rs`, `os_windows.rs` or `os_other.rs`.
//! - `unix_flags` — the interface state from the `getifaddrs` flags
//! - `own_adapter` — the adapter that the own tunnel creates on Windows
//! - `socket` — the sockets bound to a named interface
//! - `types` — the shared types of the binding facade

#[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
mod unix_flags;

#[cfg_attr(any(target_os = "linux", target_os = "android"), path = "os_linux.rs")]
#[cfg_attr(target_os = "macos", path = "os_macos.rs")]
#[cfg_attr(target_os = "windows", path = "os_windows.rs")]
#[cfg_attr(
    not(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "windows"
    )),
    path = "os_other.rs"
)]
mod os;
// Its users live in the net-hyper transport.
#[cfg_attr(not(feature = "net-hyper"), allow(dead_code))]
mod own_adapter;
mod socket;
mod types;

#[cfg(test)]
pub(crate) mod test_support;

#[allow(unused_imports)] // the tunnel feature checks the address against the copy of tun2proxy
pub(crate) use own_adapter::{is_own_adapter, is_own_interface, OWN_TUNNEL_V4};
pub use socket::{bind_udp, bind_udp_at, check, connect_tcp, state_of};
pub use types::{BindError, ExitIfaceInfo, IfaceState, OutIface};
