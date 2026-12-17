# window/

The crate `meshtown-window`: the native window that shows the node page. It uses `tao` and `wry` (the system web
view).

- **Who starts it.** The tray starts `meshtown-window` as a child process. The binary must be next to the tray
  binary. The tray sends commands to its standard input, one line per command (`open <url>`). The tray side is in
  `core/gui/tray/window_child.rs`.
- **If it is missing.** If the window does not start, the tray opens the page in the browser.
- **Build.** `cargo build --release -p meshtown-window`. The first build command in `docs/BUILDING.md` does not
  include it.
- **Why it is not in `platforms/`.** The trays of all three desktop systems use the same window. The crate does not
  depend on `meshtown-core`.

Layout: `src/main.rs` (entry point and exit codes), `src/command.rs` (the input lines), `src/window.rs`,
`src/nav.rs`, `src/menu.rs` (macOS menu), `src/browser.rs` (links that go to the browser), `src/log.rs`. Tests:
`src/*_tests.rs` and `tests/`.
