//! Identifiers of the tray menu items. A child module of `core`.

/// Identifier of the "Open" menu item.
pub(crate) const MENU_OPEN: &str = "open";
/// Identifier of the "About Mesh Town" menu item.
pub(crate) const MENU_ABOUT: &str = "about";
/// Identifier of the "Quit" menu item.
pub(crate) const MENU_QUIT: &str = "quit";
/// Identifier of the inactive status line item.
pub(crate) const MENU_STATUS: &str = "status";
/// Identifier of the node item that starts or stops the node.
pub(crate) const MENU_NODE: &str = "node";
/// Identifier of the inactive item with the browser proxy address.
pub(crate) const MENU_PROXY: &str = "proxy";
/// Identifier of the "Invite a member" item.
pub(crate) const MENU_INVITE: &str = "invite";
/// Identifier of the "Allow sites to open via this computer" checkbox.
pub(crate) const MENU_SERVE: &str = "serve";
/// Common id prefix of the "Exit via…" submenu leaves: the bare prefix without
/// a tail is the "As usual" item (clear the choice), the prefix + the node's `id_full` toggles that node.
pub(crate) const MENU_EXIT_PREFIX: &str = "exit:";
