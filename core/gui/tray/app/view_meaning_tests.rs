//! Tests of the words about sites and other members: they follow the strict choice and the number of members.

use super::*;
use crate::gui::tray::app::tray_texts::net_lost_status_text;
use crate::gui::tray::app::view_ring::Ring;

fn view(node: NodeState, net: NetLink, strict: bool) -> View {
    View {
        color: TrayColor::Green,
        page: PageState::Ready,
        node,
        ring: Ring::EMPTY,
        disk: None,
        net,
        strict,
    }
}

fn line(strict: bool, route: &RouteLine) -> String {
    node_status_menu_line(view(NodeState::Running, NetLink::Joined, strict), route)
}

#[test]
fn lost_single_exit_without_strict_says_sites_open_directly() {
    let route = RouteLine::Unavailable(Some("Alex".to_string()));
    assert_eq!(
        line(false, &route),
        "🔴 Alex is offline — sites open directly and see where you really are"
    );
}

#[test]
fn lost_single_exit_with_strict_says_sites_do_not_open() {
    let route = RouteLine::Unavailable(Some("Alex".to_string()));
    assert_eq!(
        line(true, &route),
        "🔴 Alex is offline — sites don't open until it's back"
    );
}

#[test]
fn lost_several_exits_follow_the_strict_choice() {
    let route = RouteLine::Unavailable(None);
    assert_eq!(
        line(false, &route),
        "Chosen members are offline — sites open directly and see where you really are"
    );
    assert_eq!(
        line(true, &route),
        "Chosen members are offline — sites don't open"
    );
}

#[test]
fn stopped_node_follows_the_strict_choice() {
    let status = |strict| {
        node_status_menu_line(
            view(NodeState::Absent, NetLink::NoNetwork, strict),
            &RouteLine::Direct,
        )
    };
    assert_eq!(
        status(false),
        "Mesh Town is stopped — sites in the browser open directly, without an exit"
    );
    assert_eq!(
        status(true),
        "Mesh Town is stopped — sites in the browser don't open"
    );
}

#[test]
fn grey_line_without_other_members_says_only_you() {
    assert_eq!(net_lost_status_text(0), "Only you in your town for now");
}

#[test]
fn grey_line_with_one_other_member_names_it() {
    assert_eq!(net_lost_status_text(1), "The other member is offline");
}

#[test]
fn grey_line_with_many_other_members_says_all_are_offline() {
    assert_eq!(net_lost_status_text(4), "All other members are offline");
}
