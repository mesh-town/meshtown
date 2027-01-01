//! Tests of `view`: the tray status line / tooltip — `node_status_menu_line` by `NodeState`, `page`, color and route.

use super::*;

// `tooltip()` was removed (the tooltip = `node_status_menu_line`) — its replacement is below, `mod status_line`.

/// The tray status line / tooltip: the text depends on `NodeState`, and for `Running`
/// also on `page`/`color`/the route.
mod status_line {
    use super::*;

    #[test]
    fn absent_is_stopped() {
        let view = View {
            color: TrayColor::Grey,
            page: PageState::Unavailable,
            node: NodeState::Absent,
            ring: Ring::EMPTY,
            disk: None,
            net: NetLink::NoNetwork,
            strict: false,
        };
        assert_eq!(
            node_status_menu_line(view, &RouteLine::Direct),
            "Mesh Town is stopped — sites in the browser open directly, without an exit"
        );
    }

    #[test]
    fn starting_is_launching() {
        let view = View {
            color: TrayColor::Grey,
            page: PageState::Starting,
            node: NodeState::Starting,
            ring: Ring::EMPTY,
            disk: None,
            net: NetLink::NoNetwork,
            strict: false,
        };
        assert_eq!(
            node_status_menu_line(view, &RouteLine::Direct),
            "Mesh Town is starting…"
        );
    }

    #[test]
    fn stopping_is_stopping() {
        let view = View {
            color: TrayColor::Grey,
            page: PageState::Unavailable,
            node: NodeState::Stopping,
            ring: Ring::EMPTY,
            disk: None,
            net: NetLink::NoNetwork,
            strict: false,
        };
        assert_eq!(
            node_status_menu_line(view, &RouteLine::Direct),
            "Mesh Town is stopping…"
        );
    }

    #[test]
    fn unknown_is_not_responding() {
        // given: the initial view before the first poll (View::initial())
        assert_eq!(
            node_status_menu_line(View::initial(), &RouteLine::Direct),
            "Mesh Town is not responding"
        );
    }

    #[test]
    fn unknown_with_port_busy_names_the_port() {
        let view = View {
            color: TrayColor::Grey,
            page: PageState::PortBusy(7777),
            node: NodeState::Unknown,
            ring: Ring::EMPTY,
            disk: None,
            net: NetLink::NoNetwork,
            strict: false,
        };
        assert_eq!(
            node_status_menu_line(view, &RouteLine::Direct),
            "Mesh Town isn't running: another program uses page port 7777"
        );
    }

    #[test]
    fn unknown_with_another_node_names_the_version_and_the_settings() {
        let view = View {
            page: PageState::OtherNode(7777),
            ..View::initial()
        };
        assert_eq!(
            node_status_menu_line(view, &RouteLine::Direct),
            "Mesh Town on port 7777 is an older version or has other settings"
        );
    }

    #[test]
    fn unknown_with_page_disabled_says_icon_does_not_see_node() {
        let view = View {
            color: TrayColor::Grey,
            page: PageState::Disabled,
            node: NodeState::Unknown,
            ring: Ring::EMPTY,
            disk: None,
            net: NetLink::NoNetwork,
            strict: false,
        };
        assert_eq!(
            node_status_menu_line(view, &RouteLine::Direct),
            "The icon can't reach Mesh Town: the page is off"
        );
    }

    #[test]
    fn unknown_initial_view_stays_not_responding() {
        let view = View::initial();
        assert_eq!(view.node, NodeState::Unknown);
        assert_eq!(
            node_status_menu_line(view, &RouteLine::Direct),
            "Mesh Town is not responding"
        );
    }

    #[test]
    fn running_with_page_unavailable_is_not_responding() {
        // given: our own node is running, but HTTP on its page is silent (RUNNING_UNAVAILABLE_VIEW)
        let view = View {
            color: TrayColor::Grey,
            page: PageState::Unavailable,
            node: NodeState::Running,
            ring: Ring::EMPTY,
            disk: None,
            net: NetLink::NoNetwork,
            strict: false,
        };
        assert_eq!(
            node_status_menu_line(view, &RouteLine::Direct),
            "Mesh Town is not responding"
        );
    }

    #[test]
    fn running_grey_ready_is_offline() {
        // given: the page answered (Ready), but facts_from_json gave grey — there is no network (`network: null`)
        let view = View {
            color: TrayColor::Grey,
            page: PageState::Ready,
            node: NodeState::Running,
            ring: Ring::EMPTY,
            disk: None,
            net: NetLink::NoNetwork,
            strict: false,
        };
        assert_eq!(
            node_status_menu_line(view, &RouteLine::Direct),
            "You haven't joined a town yet".to_string()
        );
    }

    fn running_green() -> View {
        View {
            color: TrayColor::Green,
            page: PageState::Ready,
            node: NodeState::Running,
            ring: Ring::EMPTY,
            disk: None,
            net: NetLink::NoNetwork,
            strict: false,
        }
    }

    #[test]
    fn running_green_direct_route() {
        let view = View {
            color: TrayColor::GreenOutline,
            ..running_green()
        };
        assert_eq!(
            node_status_menu_line(view, &RouteLine::Direct),
            "In the browser, sites open directly"
        );
    }

    #[test]
    fn running_green_via_named_exit() {
        let route = RouteLine::Via("Alex".to_string());
        assert_eq!(
            node_status_menu_line(running_green(), &route),
            "In the browser, sites open through Alex"
        );
    }

    #[test]
    fn running_green_via_exit_through_another_member() {
        let route = RouteLine::ViaRelay("Alex".to_string());
        assert_eq!(
            node_status_menu_line(running_green(), &route),
            "In the browser, sites open through Alex (reached through another member)"
        );
    }

    #[test]
    fn running_green_single_exit_unavailable() {
        let route = RouteLine::Unavailable(Some("Alex".to_string()));
        assert_eq!(
            node_status_menu_line(running_green(), &route),
            "🔴 Alex is offline — sites open directly and see where you really are"
        );
    }

    #[test]
    fn running_green_several_exits_unavailable() {
        let route = RouteLine::Unavailable(None);
        assert_eq!(
            node_status_menu_line(running_green(), &route),
            "Chosen members are offline — sites open directly and see where you really are"
        );
    }

    /// Guard: the tray texts never put "Mesh Town" next to "town" (`Mesh Town (town|is in|can be in)`) and never
    /// say "network" for a group of computers.
    #[test]
    fn tray_texts_keep_the_town_wording() {
        let nodes = [
            NodeState::Absent,
            NodeState::Starting,
            NodeState::Stopping,
            NodeState::Unknown,
            NodeState::Running,
        ];
        let colors = [
            TrayColor::Grey,
            TrayColor::Green,
            TrayColor::GreenOutline,
            TrayColor::Red,
        ];
        let pages = [
            PageState::Ready,
            PageState::Starting,
            PageState::Unavailable,
        ];
        let links = [
            NetLink::NoNetwork,
            NetLink::Connecting,
            NetLink::Lost(2),
            NetLink::Joined,
        ];
        for route in &routes() {
            for node in nodes {
                for color in colors {
                    for page in pages {
                        for net in links {
                            let view = View {
                                color,
                                page,
                                node,
                                ring: Ring::EMPTY,
                                disk: None,
                                net,
                                strict: false,
                            };
                            assert_names_network(&node_status_menu_line(view, route));
                            assert_names_network(&page_text(view));
                        }
                    }
                }
            }
        }
    }

    fn routes() -> [RouteLine; 4] {
        [
            RouteLine::Direct,
            RouteLine::Via("Alex".to_string()),
            RouteLine::Unavailable(Some("Alex".to_string())),
            RouteLine::Unavailable(None),
        ]
    }

    fn assert_names_network(text: &str) {
        for bad in [
            "Mesh Town town",
            "Mesh Town is in",
            "Mesh Town can be in",
            "network",
        ] {
            assert!(
                !text.contains(bad),
                "tray text breaks the town wording ({bad:?}): {text:?}"
            );
        }
    }
}

#[test]
fn status_line_names_overloaded_exit() {
    // given: a running node in a network, the chosen exit says it is overloaded
    let view = View {
        color: TrayColor::Green,
        page: PageState::Ready,
        node: NodeState::Running,
        ring: Ring::EMPTY,
        disk: None,
        net: NetLink::Joined,
        strict: false,
    };

    // when
    let line = node_status_menu_line(view, &RouteLine::ViaBusy("Sedge".to_string()));

    // then
    assert_eq!(line, "🟠 Sedge is overloaded — some sites may not open");
}
