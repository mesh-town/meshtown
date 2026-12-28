//! The exits of one network by country: a submenu per country with "Any" and its members, then the members
//! without a country. Plain rows: no `muda` here.
//! What it does not do: it reads no snapshot — `nets_rows` passes the items and the chosen country in.
//! Links: `nets_rows::exit_rows` calls `country_rows`; `tray::exit_menu` applies the rows.

use std::collections::BTreeSet;

use super::exit_menu::{ExitItem, OFFLINE_EXIT_MARK};
use super::nets_rows::{RowKind, RowSpec};
use super::tray_texts::{chosen_country_text, offline_country_text, ANY_EXIT_TEXT};

/// The countries by code, then the members without a country. `chosen` is `route.country`: it has its
/// submenu even when no member offers it. `slot_prefix` is empty or `"<slot>:"`.
pub(super) fn country_rows(
    items: &[ExitItem],
    chosen: Option<&str>,
    slot_prefix: &str,
) -> Vec<RowSpec> {
    let mut codes: BTreeSet<&str> = items.iter().filter_map(|i| i.country.as_deref()).collect();
    codes.extend(chosen);
    let countries = codes
        .into_iter()
        .map(|code| country_row(items, code, chosen == Some(code), slot_prefix));
    let outside = items
        .iter()
        .filter(|i| i.country.is_none())
        .map(|item| exit_leaf(item, slot_prefix));
    countries.chain(outside).collect()
}

fn country_row(items: &[ExitItem], code: &str, chosen: bool, slot_prefix: &str) -> RowSpec {
    let members: Vec<&ExitItem> = items
        .iter()
        .filter(|i| i.country.as_deref() == Some(code))
        .collect();
    let id = format!("land:{slot_prefix}{code}");
    RowSpec {
        children: country_children(&members, code, chosen, slot_prefix),
        ..RowSpec::new(id, country_title(&members, code, chosen), RowKind::Submenu)
    }
}

/// The submenu has no check mark of its own, so the mark goes into the text.
fn country_title(members: &[&ExitItem], code: &str, chosen: bool) -> String {
    let online = members.iter().any(|m| m.online);
    let checked = members.iter().any(|m| m.checked);
    match (chosen && !online, chosen || checked) {
        (true, _) => offline_country_text(OFFLINE_EXIT_MARK, code),
        (false, true) => chosen_country_text(code),
        (false, false) => code.to_string(),
    }
}

fn country_children(
    members: &[&ExitItem],
    code: &str,
    chosen: bool,
    slot_prefix: &str,
) -> Vec<RowSpec> {
    let id = format!("country:{slot_prefix}{code}");
    let mut rows = vec![RowSpec {
        checked: chosen,
        ..RowSpec::new(id, ANY_EXIT_TEXT.to_string(), RowKind::Check)
    }];
    if !members.is_empty() {
        rows.push(RowSpec::separator());
    }
    rows.extend(members.iter().map(|item| exit_leaf(item, slot_prefix)));
    rows
}

fn exit_leaf(item: &ExitItem, slot_prefix: &str) -> RowSpec {
    let id = format!("exit:{slot_prefix}{}", item.id_full);
    RowSpec {
        checked: item.checked,
        secondary: !item.online,
        ..RowSpec::new(id, item.menu_text(), RowKind::Check)
    }
}

#[cfg(test)]
#[path = "exit_countries_tests.rs"]
mod tests;
