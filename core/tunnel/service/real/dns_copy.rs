//! Pure rules about the saved copy of the DNS: it never keeps the tunnel's own address, and a put-back is
//! confirmed by the services the copy names.

use super::TUN_GATEWAY;
use crate::tunnel::state::{DnsBackup, ServiceDns};

/// The copy with the tunnel's address removed from the servers of every service; the services stay (an
/// empty list means "automatic"). Other kinds are returned as they are.
pub(super) fn without_tunnel(copy: DnsBackup) -> DnsBackup {
    match copy {
        DnsBackup::Services(list) => DnsBackup::Services(list.into_iter().map(clean).collect()),
        other => other,
    }
}

fn clean(mut one: ServiceDns) -> ServiceDns {
    one.servers.retain(|s| s != TUN_GATEWAY);
    one
}

/// Whether `now` shows the copy: every service of the copy is in `now` with the same servers (other services
/// of `now` do not matter). Other kinds must be equal.
pub(super) fn covers(copy: &DnsBackup, now: &DnsBackup) -> bool {
    match (copy, now) {
        (DnsBackup::Services(want), DnsBackup::Services(have)) => {
            want.iter().all(|w| have.contains(w))
        }
        _ => copy == now,
    }
}

#[cfg(test)]
#[path = "dns_copy_tests.rs"]
mod tests;
