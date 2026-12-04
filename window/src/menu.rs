//! The application menu on macOS. The system routes Cmd+C, Cmd+V and the other edit keys through
//! the menu, so a window without an "Edit" menu cannot copy or paste.

use muda::{Menu, PredefinedMenuItem, Submenu};

/// Builds the menu and sets it as the menu of the application. The caller keeps the result alive
/// until the event loop ends.
pub fn install() -> Menu {
    let menu = build().unwrap_or_else(|_| Menu::new());
    menu.init_for_nsapp();
    menu
}

fn build() -> muda::Result<Menu> {
    let app = Submenu::with_items(
        "Mesh Town",
        true,
        &[
            &PredefinedMenuItem::hide(None),
            &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::quit(None),
        ],
    )?;
    let edit = Submenu::with_items(
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(None),
            &PredefinedMenuItem::redo(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::cut(None),
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::paste(None),
            &PredefinedMenuItem::select_all(None),
        ],
    )?;
    let window = Submenu::with_items(
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(None),
            &PredefinedMenuItem::close_window(None),
        ],
    )?;
    Menu::with_items(&[&app, &edit, &window])
}
