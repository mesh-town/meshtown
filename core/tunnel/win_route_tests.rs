use super::guard::GuardError;
use super::win_route::{metric_fix, pick_physical, DefaultRoute};

fn route(index: u32, metric: u32, alias: &str) -> DefaultRoute {
    DefaultRoute {
        index,
        metric,
        alias: alias.to_string(),
    }
}

#[test]
fn default_route_pick_lowest_metric_non_tunnel() {
    let rows = [
        route(9, 0, "Wintun Tunnel"),
        route(7, 50, "Wi-Fi"),
        route(4, 25, "Ethernet"),
    ];
    assert_eq!(pick_physical(&rows).unwrap().index, 4);
}

#[test]
fn no_default_route_is_no_network() {
    assert_eq!(pick_physical(&[]), Err(GuardError::NoRoute));
}

#[test]
fn only_tunnel_route_is_other_tunnel() {
    let rows = [route(9, 0, "wg0")];
    assert_eq!(
        pick_physical(&rows),
        Err(GuardError::OtherTunnel("wg0".into()))
    );
}

#[test]
fn metric_fix_restores_original() {
    assert_eq!(metric_fix(Some(0), Some(200)), Some(0));
}

#[test]
fn metric_fix_skips_when_equal_or_gone() {
    assert_eq!(metric_fix(Some(0), Some(0)), None);
    assert_eq!(metric_fix(Some(0), None), None);
    assert_eq!(metric_fix(None, Some(200)), None);
}

#[test]
fn empty_alias_is_not_picked() {
    let rows = [route(3, 0, ""), route(4, 25, "Ethernet")];
    assert_eq!(pick_physical(&rows).unwrap().index, 4);
    assert_eq!(pick_physical(&[route(3, 0, "")]), Err(GuardError::NoRoute));
}
