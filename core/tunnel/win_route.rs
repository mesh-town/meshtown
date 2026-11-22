//! Windows default route: which adapter it leaves through, and its metric, which the route setup of the tunnel
//! library changes and does not put back. The choice and the correction are pure functions; the IP Helper calls
//! around them are thin.

use super::guard::{is_tunnel_name, GuardError};

/// One default (`0.0.0.0/0`) route of the routing table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DefaultRoute {
    pub index: u32,
    pub metric: u32,
    /// The adapter's friendly name.
    pub alias: String,
}

fn is_tunnel_alias(alias: &str) -> bool {
    is_tunnel_name(alias) || alias.to_ascii_lowercase().contains("wintun")
}

/// The route of the physical adapter: the lowest metric among those that are not a tunnel's.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn pick_physical(rows: &[DefaultRoute]) -> Result<&DefaultRoute, GuardError> {
    // A row whose adapter name could not be read cannot be bound to: it never takes part.
    let named: Vec<&DefaultRoute> = rows.iter().filter(|r| !r.alias.is_empty()).collect();
    let physical = named
        .iter()
        .filter(|r| !is_tunnel_alias(&r.alias))
        .min_by_key(|r| r.metric);
    match (physical, named.first()) {
        (Some(row), _) => Ok(row),
        (None, Some(tunnel)) => Err(GuardError::OtherTunnel(tunnel.alias.clone())),
        (None, None) => Err(GuardError::NoRoute),
    }
}

/// The metric to put back: the one from before when the route is still there with another one.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn metric_fix(before: Option<u32>, after: Option<u32>) -> Option<u32> {
    match (before, after) {
        (Some(was), Some(now)) if was != now => Some(was),
        _ => None,
    }
}

/// What the helper remembers before the tunnel comes up: the adapter and its default route's metric.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct RouteMemo {
    #[cfg_attr(not(windows), allow(dead_code))]
    saved: Option<(u32, u32)>,
}

/// Remembers the default route's metric (a no-op off Windows).
pub(crate) fn remember() -> RouteMemo {
    #[cfg(windows)]
    let saved = sys::default_routes()
        .ok()
        .and_then(|rows| pick_physical(&rows).ok().map(|r| (r.index, r.metric)));
    #[cfg(not(windows))]
    let saved = None;
    RouteMemo { saved }
}

/// Puts the remembered metric back after the tunnel's own rollback (a no-op off Windows).
pub(crate) fn restore(memo: RouteMemo) {
    #[cfg(windows)]
    if let Some((index, before)) = memo.saved {
        let now = sys::metric_of(index);
        if let Some(metric) = metric_fix(Some(before), now) {
            let _ = sys::set_metric(index, metric);
        }
    }
    #[cfg(not(windows))]
    let _ = memo;
}

/// The friendly name of the adapter the default route leaves through.
#[cfg(windows)]
pub(crate) fn physical_alias() -> Result<String, GuardError> {
    let rows = sys::default_routes().map_err(|_| GuardError::NoRoute)?;
    pick_physical(&rows).map(|r| r.alias.clone())
}

#[cfg(windows)]
mod sys {
    use std::io;

    use windows_sys::Win32::NetworkManagement::IpHelper::{
        ConvertInterfaceIndexToLuid, ConvertInterfaceLuidToAlias, FreeMibTable, GetIpForwardTable2,
        SetIpForwardEntry2, MIB_IPFORWARD_ROW2, MIB_IPFORWARD_TABLE2,
    };
    use windows_sys::Win32::NetworkManagement::Ndis::NET_LUID_LH;
    use windows_sys::Win32::Networking::WinSock::AF_INET;

    use super::DefaultRoute;

    const NO_ERROR: u32 = 0;
    const ALIAS_CAPACITY: usize = 257;

    fn check(code: u32) -> io::Result<()> {
        match code {
            NO_ERROR => Ok(()),
            code => Err(io::Error::from_raw_os_error(code as i32)),
        }
    }

    fn is_default(row: &MIB_IPFORWARD_ROW2) -> bool {
        // SAFETY: the table was asked for AF_INET, so the prefix is an IPv4 address.
        let addr = unsafe { row.DestinationPrefix.Prefix.Ipv4.sin_addr.S_un.S_addr };
        row.DestinationPrefix.PrefixLength == 0 && addr == 0
    }

    /// All IPv4 rows of the routing table that are default routes.
    fn rows() -> io::Result<Vec<MIB_IPFORWARD_ROW2>> {
        let mut table: *mut MIB_IPFORWARD_TABLE2 = std::ptr::null_mut();
        // SAFETY: `table` is a valid out-pointer; the table is freed below.
        check(unsafe { GetIpForwardTable2(AF_INET, &mut table) })?;
        // SAFETY: on success `table` points to `NumEntries` rows, valid until `FreeMibTable`.
        let all = unsafe {
            std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize)
        };
        let found = all.iter().filter(|r| is_default(r)).cloned().collect();
        // SAFETY: `table` came from `GetIpForwardTable2` and is not used after this.
        unsafe { FreeMibTable(table.cast()) };
        Ok(found)
    }

    fn alias_of(index: u32) -> io::Result<String> {
        // SAFETY: an all-zero LUID is a valid value of this plain union.
        let mut luid: NET_LUID_LH = unsafe { std::mem::zeroed() };
        // SAFETY: `luid` is a valid out-pointer.
        check(unsafe { ConvertInterfaceIndexToLuid(index, &mut luid) })?;
        let mut buf = [0u16; ALIAS_CAPACITY];
        // SAFETY: `buf` holds `ALIAS_CAPACITY` wide characters and the call writes a NUL-terminated name.
        check(unsafe { ConvertInterfaceLuidToAlias(&luid, buf.as_mut_ptr(), ALIAS_CAPACITY) })?;
        let len = buf.iter().position(|c| *c == 0).unwrap_or(ALIAS_CAPACITY);
        Ok(String::from_utf16_lossy(&buf[..len]))
    }

    pub(super) fn default_routes() -> io::Result<Vec<DefaultRoute>> {
        let mut out = Vec::new();
        for row in rows()? {
            let alias = alias_of(row.InterfaceIndex).unwrap_or_default();
            out.push(DefaultRoute {
                index: row.InterfaceIndex,
                metric: row.Metric,
                alias,
            });
        }
        Ok(out)
    }

    /// The metric of the default route of an adapter, if it has one.
    pub(super) fn metric_of(index: u32) -> Option<u32> {
        let found = rows().ok()?;
        found
            .iter()
            .find(|r| r.InterfaceIndex == index)
            .map(|r| r.Metric)
    }

    pub(super) fn set_metric(index: u32, metric: u32) -> io::Result<()> {
        let mut row = rows()?
            .into_iter()
            .find(|r| r.InterfaceIndex == index)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        row.Metric = metric;
        // SAFETY: `row` is a complete row read from the table.
        check(unsafe { SetIpForwardEntry2(&row) })
    }
}
