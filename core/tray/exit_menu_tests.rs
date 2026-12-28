//! Tests of the exits submenu rows: an offline item is dimmed, regardless of the "chosen" mark.

use super::*;
use crate::tray::app::exit_menu::{disabled_exit_menu, ExitItem};
use crate::tray::app::proxy_state::{ProxyOff, ProxyState};

fn secondary_of(checked: bool, online: bool) -> bool {
    let mut menu = disabled_exit_menu(ProxyState::Off(ProxyOff::DisabledInSettings));
    menu.items.push(ExitItem {
        id_full: "bb22full".to_string(),
        label: "Sedge".to_string(),
        checked,
        online,
        country: None,
    });
    exit_rows(&menu)[0].secondary
}

#[test]
fn offline_item_is_secondary() {
    assert!(secondary_of(false, false));
}

#[test]
fn selected_offline_item_is_secondary() {
    assert!(secondary_of(true, false));
}

#[test]
fn online_item_is_default() {
    assert!(!secondary_of(false, true));
}

mod shape {
    use super::*;

    fn rows_of(ids: &[&str], checked: &str) -> Vec<RowSpec> {
        let mut menu = disabled_exit_menu(ProxyState::Off(ProxyOff::DisabledInSettings));
        menu.items = ids
            .iter()
            .map(|id| ExitItem {
                id_full: id.to_string(),
                label: id.to_string(),
                checked: *id == checked,
                online: true,
                country: None,
            })
            .collect();
        exit_rows(&menu)
    }

    #[test]
    fn another_mark_keeps_the_shape() {
        let before = rows_of(&["alpha", "beta"], "alpha");
        let after = rows_of(&["alpha", "beta"], "beta");

        assert_eq!(shape_key(&before), shape_key(&after));
    }

    #[test]
    fn a_new_member_changes_the_shape() {
        let before = rows_of(&["alpha"], "");
        let after = rows_of(&["alpha", "beta"], "");

        assert_ne!(shape_key(&before), shape_key(&after));
    }

    #[test]
    fn a_new_country_changes_the_shape() {
        let mut menu = disabled_exit_menu(ProxyState::Off(ProxyOff::DisabledInSettings));
        menu.country = Some("RU".to_string());
        let before = exit_rows(&menu);
        menu.country = Some("TH".to_string());

        assert_ne!(shape_key(&before), shape_key(&exit_rows(&menu)));
    }

    #[test]
    fn a_new_member_of_a_country_changes_the_shape() {
        let mut menu = disabled_exit_menu(ProxyState::Off(ProxyOff::DisabledInSettings));
        menu.country = Some("RU".to_string());
        let before = exit_rows(&menu);
        menu.items.push(ExitItem {
            id_full: "alpha".to_string(),
            label: "alpha".to_string(),
            checked: false,
            online: true,
            country: Some("RU".to_string()),
        });

        assert_ne!(shape_key(&before), shape_key(&exit_rows(&menu)));
    }
}
